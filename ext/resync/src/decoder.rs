//! Stateful bounded synchronization and packet normalization.

use rustduck_ext_transport_stream::TS_PACKET_SIZE;

use crate::PacketLayout;
use crate::config::{ConfigError, RecordResyncConfig, ResyncConfig, ResyncError};
use crate::layout::RecordLayout;

const SYNC_BYTE: u8 = 0x47;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DecoderLayout {
    Standard(PacketLayout),
    Record(RecordLayout),
}

impl DecoderLayout {
    fn layout(self) -> RecordLayout {
        match self {
            Self::Standard(layout) => match layout.record_layout() {
                Some(layout) => layout,
                None => unreachable!("detected standard layouts are concrete"),
            },
            Self::Record(layout) => layout,
        }
    }

    const fn standard_layout(self) -> Option<PacketLayout> {
        match self {
            Self::Standard(layout) => Some(layout),
            Self::Record(_) => None,
        }
    }
}

/// A bounded, stateful transport-stream resynchronizer.
#[derive(Debug)]
pub struct ResyncDecoder {
    layouts: LayoutSelection,
    max_buffer_size: usize,
    continue_sync: bool,
    keep_record_size: bool,
    buffer: Vec<u8>,
    start: usize,
    detected_layout: Option<DecoderLayout>,
    stalled: bool,
}

#[derive(Clone, Copy, Debug)]
enum LayoutSelection {
    Detect,
    Standard(PacketLayout),
    Record(RecordLayout),
}

impl ResyncDecoder {
    /// Creates a decoder with bounded synchronization storage for the standard
    /// 188-, 192-, or 204-byte layouts, normalizing output to 188-byte TS
    /// packets.
    ///
    /// # Errors
    ///
    /// Returns an error if `max_buffer_size` cannot hold four records of the
    /// largest permitted layout.
    pub fn new(config: ResyncConfig) -> Result<Self, ConfigError> {
        let layouts = match config.layout {
            PacketLayout::Detect => LayoutSelection::Detect,
            layout => LayoutSelection::Standard(layout),
        };
        Self::from_parts(layouts, config.max_buffer_size, config.continue_sync, false)
    }

    /// Creates a decoder with an arbitrary validated record layout.
    ///
    /// # Errors
    ///
    /// Returns an error if `max_buffer_size` cannot hold the four-record
    /// synchronization confirmation required by `config.layout()`.
    pub fn new_record(config: RecordResyncConfig) -> Result<Self, ConfigError> {
        Self::from_parts(
            LayoutSelection::Record(config.layout()),
            config.max_buffer_size,
            config.continue_sync,
            config.keep_record_size,
        )
    }

    fn from_parts(
        layouts: LayoutSelection,
        max_buffer_size: usize,
        continue_sync: bool,
        keep_record_size: bool,
    ) -> Result<Self, ConfigError> {
        let minimum = match layouts {
            LayoutSelection::Detect => PacketLayout::Rs204
                .record_layout()
                .expect("standard layout")
                .confirmation_bytes(),
            LayoutSelection::Standard(layout) => layout
                .record_layout()
                .expect("standard layout")
                .confirmation_bytes(),
            LayoutSelection::Record(layout) => layout.confirmation_bytes(),
        };
        if max_buffer_size < minimum {
            return Err(ConfigError::BufferTooSmall {
                minimum,
                actual: max_buffer_size,
            });
        }
        Ok(Self {
            layouts,
            max_buffer_size,
            continue_sync,
            keep_record_size,
            buffer: Vec::new(),
            start: 0,
            detected_layout: None,
            stalled: false,
        })
    }

    /// Feeds arbitrary chunks and appends normalized 188-byte packets to
    /// `output`, unless [`RecordResyncConfig::keep_record_size`] used by
    /// [`Self::new_record`] enables complete-record output.
    ///
    /// # Errors
    ///
    /// Returns [`ResyncError::Stalled`] instead of silently dropping bytes when
    /// a synchronization point cannot be found within `max_buffer_size`. After
    /// lock, a bad sync byte returns [`ResyncError::LostSynchronization`] for a
    /// standard layout or [`ResyncError::LostRecordSynchronization`] for a
    /// custom layout when `continue_sync` is false. When `continue_sync` is
    /// true, the decoder restarts its search.
    pub fn push(&mut self, mut input: &[u8], output: &mut Vec<u8>) -> Result<(), ResyncError> {
        self.stalled = false;
        while !input.is_empty() {
            self.compact();
            let room = self.max_buffer_size - self.buffered_len();
            if room == 0 {
                return self.stall();
            }
            let count = room.min(input.len());
            self.buffer.extend_from_slice(&input[..count]);
            input = &input[count..];
            self.decode(output)?;
        }
        if self.detected_layout.is_none() && self.buffered_len() == self.max_buffer_size {
            return self.stall();
        }
        Ok(())
    }

    /// Finishes the stream and discards an incomplete trailing record.
    ///
    /// The caller can determine an empty input stream from its output count.
    /// This method never invents a packet from incomplete data.
    pub fn finish(&mut self, output: &mut Vec<u8>) -> Result<(), ResyncError> {
        self.decode(output)?;
        self.reset();
        Ok(())
    }

    /// Clears buffered bytes, the detected layout, and stalled state.
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.start = 0;
        self.detected_layout = None;
        self.stalled = false;
    }

    /// Returns the currently confirmed standard layout, if any.
    ///
    /// A decoder created by [`Self::new_record`] returns `None`; use the
    /// validated layout from [`RecordResyncConfig::layout`] instead.
    #[must_use]
    pub const fn detected_layout(&self) -> Option<PacketLayout> {
        match self.detected_layout {
            Some(layout) => layout.standard_layout(),
            None => None,
        }
    }

    /// Returns whether the latest [`Self::push`] exhausted the bounded search
    /// buffer without confirming synchronization.
    #[must_use]
    pub const fn is_stalled(&self) -> bool {
        self.stalled
    }

    /// Returns bytes currently retained for synchronization.
    #[must_use]
    pub fn buffered_len(&self) -> usize {
        self.buffer.len() - self.start
    }

    fn stall<T>(&mut self) -> Result<T, ResyncError> {
        self.stalled = true;
        Err(ResyncError::Stalled {
            max_buffer_size: self.max_buffer_size,
        })
    }

    fn decode(&mut self, output: &mut Vec<u8>) -> Result<(), ResyncError> {
        loop {
            let layout = match self.detected_layout {
                Some(layout) => layout,
                None => match self.find_layout() {
                    Some((start, layout)) => {
                        self.start += start;
                        self.detected_layout = Some(layout);
                        layout
                    }
                    None => return Ok(()),
                },
            };
            let layout_details = layout.layout();
            let record_size = layout_details.record_size();
            let sync_offset = layout_details.header_size();
            if self.buffered_len() < record_size {
                return Ok(());
            }
            if self.buffer[self.start + sync_offset] != SYNC_BYTE {
                if !self.continue_sync {
                    return match layout {
                        DecoderLayout::Standard(layout) => {
                            Err(ResyncError::LostSynchronization { layout })
                        }
                        DecoderLayout::Record(layout) => {
                            Err(ResyncError::LostRecordSynchronization {
                                record_size: layout.record_size(),
                                header_size: layout.header_size(),
                            })
                        }
                    };
                }
                self.start += 1;
                self.detected_layout = None;
                continue;
            }
            if self.keep_record_size {
                output.extend_from_slice(&self.buffer[self.start..self.start + record_size]);
            } else {
                output.extend_from_slice(
                    &self.buffer
                        [self.start + sync_offset..self.start + sync_offset + TS_PACKET_SIZE],
                );
            }
            self.start += record_size;
            self.compact();
        }
    }

    fn find_layout(&self) -> Option<(usize, DecoderLayout)> {
        const DETECTED: [DecoderLayout; 3] = [
            DecoderLayout::Standard(PacketLayout::Ts188),
            DecoderLayout::Standard(PacketLayout::M2ts192),
            DecoderLayout::Standard(PacketLayout::Rs204),
        ];
        let bytes = &self.buffer[self.start..];
        for start in 0..bytes.len() {
            match self.layouts {
                LayoutSelection::Detect => {
                    for layout in DETECTED {
                        if confirms_layout(bytes, start, layout) {
                            return Some((start, layout));
                        }
                    }
                }
                LayoutSelection::Standard(layout) => {
                    let layout = DecoderLayout::Standard(layout);
                    if confirms_layout(bytes, start, layout) {
                        return Some((start, layout));
                    }
                }
                LayoutSelection::Record(layout) => {
                    let layout = DecoderLayout::Record(layout);
                    if confirms_layout(bytes, start, layout) {
                        return Some((start, layout));
                    }
                }
            }
        }
        None
    }

    fn compact(&mut self) {
        if self.start != 0 {
            self.buffer.drain(..self.start);
            self.start = 0;
        }
    }
}

fn confirms_layout(bytes: &[u8], start: usize, layout: DecoderLayout) -> bool {
    let layout = layout.layout();
    let record_size = layout.record_size();
    let sync_offset = layout.header_size();
    bytes.len() - start >= layout.confirmation_bytes()
        && (0..4).all(|index| bytes[start + sync_offset + index * record_size] == SYNC_BYTE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(layout: RecordLayout, counter: u8) -> Vec<u8> {
        let mut bytes = vec![0xFF; layout.record_size()];
        bytes[layout.header_size()] = SYNC_BYTE;
        bytes[layout.header_size() + 3] = 0x10 | counter;
        bytes
    }

    fn stream(layout: RecordLayout, counters: std::ops::Range<u8>) -> Vec<u8> {
        counters
            .flat_map(|counter| record(layout, counter))
            .collect()
    }

    fn standard_layout(layout: PacketLayout) -> RecordLayout {
        layout.record_layout().expect("concrete layout")
    }

    #[test]
    fn normalizes_all_standard_layouts() {
        for layout in [
            PacketLayout::Ts188,
            PacketLayout::M2ts192,
            PacketLayout::Rs204,
        ] {
            let input = stream(standard_layout(layout), 0..5);
            let mut decoder = ResyncDecoder::new(ResyncConfig::default()).expect("decoder");
            let mut output = Vec::new();
            decoder.push(&input, &mut output).expect("decode");

            assert_eq!(decoder.detected_layout(), Some(layout));
            assert_eq!(output.len(), 5 * TS_PACKET_SIZE);
        }
    }

    #[test]
    fn normalizes_custom_208_byte_records_with_a_four_byte_header() {
        let config = RecordResyncConfig::new(208, 4).expect("config");
        let layout = config.layout();
        let input = [vec![0xAA; 17], stream(layout, 0..5)].concat();
        let mut decoder = ResyncDecoder::new_record(RecordResyncConfig {
            max_buffer_size: layout.confirmation_bytes() + 17,
            ..config
        })
        .expect("decoder");
        let mut output = Vec::new();
        for chunk in input.chunks(79) {
            decoder.push(chunk, &mut output).expect("decode chunk");
        }

        assert_eq!(decoder.detected_layout(), None);
        assert_eq!(output.len(), 5 * TS_PACKET_SIZE);
        assert_eq!(output[3], 0x10);
        assert_eq!(output[TS_PACKET_SIZE + 3], 0x11);
    }

    #[test]
    fn preserves_custom_records_when_requested() {
        let config = RecordResyncConfig::new(208, 4).expect("config");
        let layout = config.layout();
        let input = stream(layout, 0..5);
        let mut decoder = ResyncDecoder::new_record(RecordResyncConfig {
            keep_record_size: true,
            ..config
        })
        .expect("decoder");
        let mut output = Vec::new();

        decoder.push(&input, &mut output).expect("decode");
        assert_eq!(output, input);
    }

    #[test]
    fn detects_sync_across_fragmented_input() {
        let input = [
            vec![0xAA; 17],
            stream(standard_layout(PacketLayout::M2ts192), 0..5),
        ]
        .concat();
        let mut decoder = ResyncDecoder::new(ResyncConfig::default()).expect("decoder");
        let mut output = Vec::new();
        for chunk in input.chunks(127) {
            decoder.push(chunk, &mut output).expect("decode chunk");
        }

        assert_eq!(decoder.detected_layout(), Some(PacketLayout::M2ts192));
        assert_eq!(output.len(), 5 * TS_PACKET_SIZE);
    }

    #[test]
    fn reports_and_exposes_stall_without_discarding_the_search_tail() {
        let maximum = PacketLayout::Rs204
            .record_layout()
            .expect("layout")
            .confirmation_bytes();
        let mut decoder = ResyncDecoder::new(ResyncConfig {
            layout: PacketLayout::Detect,
            max_buffer_size: maximum,
            ..ResyncConfig::default()
        })
        .expect("decoder");
        let mut output = Vec::new();

        assert_eq!(
            decoder.push(&vec![0; 16 * 1024], &mut output),
            Err(ResyncError::Stalled {
                max_buffer_size: maximum,
            })
        );
        assert!(decoder.is_stalled());
        assert_eq!(decoder.buffered_len(), maximum);
        assert!(output.is_empty());
    }

    #[test]
    fn finish_discards_incomplete_record() {
        let mut decoder = ResyncDecoder::new(ResyncConfig::default()).expect("decoder");
        let mut output = Vec::new();
        decoder
            .push(
                &stream(standard_layout(PacketLayout::Ts188), 0..4),
                &mut output,
            )
            .expect("decode");
        decoder.push(&[0x47; 10], &mut output).expect("tail");
        decoder.finish(&mut output).expect("finish");

        assert_eq!(output.len(), 4 * TS_PACKET_SIZE);
        assert_eq!(decoder.buffered_len(), 0);
        assert!(!decoder.is_stalled());
    }

    #[test]
    fn returns_custom_layout_loss_without_continuing_sync() {
        let config = RecordResyncConfig::new(208, 4).expect("config");
        let layout = config.layout();
        let mut input = stream(layout, 0..5);
        input[4 * layout.record_size() + layout.header_size()] = 0;
        let mut decoder = ResyncDecoder::new_record(config).expect("decoder");
        let mut output = Vec::new();

        assert_eq!(
            decoder.push(&input, &mut output),
            Err(ResyncError::LostRecordSynchronization {
                record_size: 208,
                header_size: 4,
            })
        );
        assert_eq!(output.len(), 4 * TS_PACKET_SIZE);
    }

    #[test]
    fn can_continue_search_after_lost_sync() {
        let layout = standard_layout(PacketLayout::Ts188);
        let mut input = stream(layout, 0..5);
        input[4 * TS_PACKET_SIZE] = 0;
        input.extend(stream(layout, 5..10));
        let mut decoder = ResyncDecoder::new(ResyncConfig {
            continue_sync: true,
            ..ResyncConfig::default()
        })
        .expect("decoder");
        let mut output = Vec::new();

        decoder.push(&input, &mut output).expect("recover");
        assert_eq!(output.len(), 9 * TS_PACKET_SIZE);
    }

    #[test]
    fn rejects_an_insufficient_bounded_buffer_for_the_selected_layout() {
        let config = RecordResyncConfig::new(208, 4).expect("config");
        let minimum = config.layout().confirmation_bytes();
        assert!(matches!(
            ResyncDecoder::new_record(RecordResyncConfig {
                max_buffer_size: minimum - 1,
                ..config
            }),
            Err(ConfigError::BufferTooSmall {
                minimum: actual_minimum,
                actual,
            }) if actual_minimum == minimum && actual == minimum - 1
        ));
    }
}
