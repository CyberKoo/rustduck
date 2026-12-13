//! Stateful bounded synchronization and packet normalization.

use rustduck_ext_transport_stream::TS_PACKET_SIZE;

use crate::PacketLayout;
use crate::config::{ConfigError, RecordResyncConfig, ResyncConfig, ResyncError};
use crate::layout::RecordLayout;

const SYNC_BYTE: u8 = 0x47;
const DETECTED: [DecoderLayout; 3] = [
    DecoderLayout::Standard(PacketLayout::Ts188),
    DecoderLayout::Standard(PacketLayout::M2ts192),
    DecoderLayout::Standard(PacketLayout::Rs204),
];

#[derive(Clone, Copy, Debug, Default)]
struct CandidateSearch {
    next_start: usize,
    confirmed: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default)]
struct LayoutSearch {
    candidates: [CandidateSearch; DETECTED.len()],
}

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
    search: LayoutSearch,
    #[cfg(test)]
    compacted_bytes: usize,
    #[cfg(test)]
    confirmation_checks: usize,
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
            search: LayoutSearch::default(),
            #[cfg(test)]
            compacted_bytes: 0,
            #[cfg(test)]
            confirmation_checks: 0,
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
                if self.detected_layout.is_some() {
                    self.decode(output)?;
                }
                if self.max_buffer_size == self.buffered_len() {
                    return self.stall();
                }
                continue;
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
        self.reset_search();
    }

    fn reset_search(&mut self) {
        self.search = LayoutSearch::default();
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
            let detected = self.detected_layout;
            let layout = match detected {
                Some(layout) => layout,
                None => match self.find_layout() {
                    Some((start, layout)) => {
                        self.start += start;
                        self.detected_layout = Some(layout);
                        self.reset_search();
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
                self.detected_layout = None;
                self.reset_search();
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
        }
    }

    fn candidate_count(&self) -> usize {
        match self.layouts {
            LayoutSelection::Detect => DETECTED.len(),
            LayoutSelection::Standard(_) | LayoutSelection::Record(_) => 1,
        }
    }

    fn candidate_layout(&self, index: usize) -> DecoderLayout {
        match self.layouts {
            LayoutSelection::Detect => DETECTED[index],
            LayoutSelection::Standard(layout) => DecoderLayout::Standard(layout),
            LayoutSelection::Record(layout) => DecoderLayout::Record(layout),
        }
    }

    fn find_layout(&mut self) -> Option<(usize, DecoderLayout)> {
        let bytes = &self.buffer[self.start..];
        let count = self.candidate_count();
        for index in 0..count {
            let layout = self.candidate_layout(index);
            let confirmation = layout.layout().confirmation_bytes();
            let mut candidate = self.search.candidates[index];
            if candidate.confirmed.is_none() {
                while bytes.len().saturating_sub(candidate.next_start) >= confirmation {
                    #[cfg(test)]
                    {
                        self.confirmation_checks += 1;
                    }
                    if confirms_layout(bytes, candidate.next_start, layout) {
                        candidate.confirmed = Some(candidate.next_start);
                        break;
                    }
                    candidate.next_start += 1;
                }
            }
            self.search.candidates[index] = candidate;
        }

        let mut best: Option<(usize, usize)> = None;
        for (index, candidate) in self.search.candidates.iter().enumerate().take(count) {
            let Some(start) = candidate.confirmed else {
                continue;
            };
            match best {
                Some((best_start, _)) if best_start <= start => {}
                _ => best = Some((start, index)),
            }
        }
        best.map(|(start, index)| (start, self.candidate_layout(index)))
    }

    fn compact(&mut self) {
        if self.start != 0 {
            #[cfg(test)]
            {
                self.compacted_bytes += self.buffered_len();
            }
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

    #[test]
    fn large_chunks_bound_compaction_work_and_preserve_packets() {
        for (record_size, header_size) in [(188, 0), (192, 4), (204, 0), (208, 4)] {
            let config = RecordResyncConfig::new(record_size, header_size).expect("config");
            let input = (0..2048)
                .flat_map(|index| record(config.layout(), (index % 16) as u8))
                .collect::<Vec<_>>();
            let expected = input
                .chunks_exact(record_size)
                .flat_map(|record| {
                    record[header_size..header_size + TS_PACKET_SIZE]
                        .iter()
                        .copied()
                })
                .collect::<Vec<_>>();
            let mut decoder = ResyncDecoder::new_record(config).expect("decoder");
            let mut output = Vec::new();
            decoder
                .push(&input, &mut output)
                .expect("decode large chunk");
            decoder.finish(&mut output).expect("finish");
            assert_eq!(output, expected);
            assert!(
                decoder.compacted_bytes <= input.len(),
                "compaction must move at most one input length"
            );
        }
    }

    #[test]
    fn long_unconfirmed_input_checks_each_candidate_once() {
        let input = vec![0; 2048];
        let mut decoder = ResyncDecoder::new(ResyncConfig::default()).expect("decoder");
        let mut output = Vec::new();

        for byte in &input {
            decoder
                .push(std::slice::from_ref(byte), &mut output)
                .expect("decode byte");
        }

        assert!(output.is_empty());
        assert_eq!(decoder.detected_layout(), None);
        assert!(
            decoder.confirmation_checks <= 3 * input.len(),
            "candidate checks {} exceeded the linear bound for {} input bytes",
            decoder.confirmation_checks,
            input.len()
        );
    }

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
    fn seamless_layout_switch_preserves_first_packet_when_continue_sync_enabled() {
        for (first, second) in [
            (PacketLayout::M2ts192, PacketLayout::Ts188),
            (PacketLayout::Ts188, PacketLayout::M2ts192),
        ] {
            let input = [
                stream(standard_layout(first), 0..4),
                stream(standard_layout(second), 4..8),
            ]
            .concat();
            let mut decoder = ResyncDecoder::new(ResyncConfig {
                continue_sync: true,
                ..ResyncConfig::default()
            })
            .expect("decoder");
            let mut output = Vec::new();
            decoder.push(&input, &mut output).expect("seamless switch");
            assert_eq!(decoder.detected_layout(), Some(second));
            assert_eq!(output.len(), 8 * TS_PACKET_SIZE);
            for (index, packet) in output.chunks_exact(TS_PACKET_SIZE).enumerate() {
                assert_eq!(packet[3] & 0x0F, index as u8);
            }
        }
    }

    #[test]
    fn push_after_lost_sync_on_full_buffer_does_not_falsely_stall() {
        let layout = standard_layout(PacketLayout::Ts188);
        let max_buffer_size = layout.confirmation_bytes();
        let mut decoder = ResyncDecoder::new(ResyncConfig {
            layout: PacketLayout::Ts188,
            max_buffer_size,
            continue_sync: false,
        })
        .expect("decoder");
        let mut output = Vec::new();
        decoder
            .push(&stream(layout, 0..4), &mut output)
            .expect("lock on Ts188");
        assert_eq!(decoder.detected_layout(), Some(PacketLayout::Ts188));

        let corrupt = vec![0x00; max_buffer_size];
        assert_eq!(
            decoder.push(&corrupt, &mut output),
            Err(ResyncError::LostSynchronization {
                layout: PacketLayout::Ts188,
            })
        );
        assert_eq!(decoder.buffered_len(), max_buffer_size);
        assert!(!decoder.is_stalled());

        assert_eq!(
            decoder.push(&[0x47], &mut output),
            Err(ResyncError::LostSynchronization {
                layout: PacketLayout::Ts188,
            })
        );
        assert!(!decoder.is_stalled());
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

    #[test]
    fn custom_confirmation_resumes_pending_search_after_partial_window() {
        let config = RecordResyncConfig::new(4096, 0).expect("config");
        let layout = config.layout();
        let confirmation = layout.confirmation_bytes();
        let mut input = vec![0xAA; 7];
        input.extend(stream(layout, 0..5));
        let split = 7 + confirmation - 1;
        let mut decoder = ResyncDecoder::new_record(config).expect("decoder");
        let mut output = Vec::new();

        for chunk in input[..split].chunks(512) {
            decoder.push(chunk, &mut output).expect("partial chunk");
        }
        assert!(output.is_empty());
        assert_eq!(decoder.detected_layout(), None);

        decoder
            .push(&input[split..], &mut output)
            .expect("complete window");
        assert_eq!(decoder.detected_layout(), None);
        assert_eq!(output.len(), 5 * TS_PACKET_SIZE);
        assert_eq!(
            decoder.confirmation_checks, 8,
            "search must resume at the pending offset without revisiting earlier bytes"
        );
    }

    #[test]
    fn pending_candidate_waits_for_its_confirmation_window() {
        let mut input = vec![0; 581];
        for offset in [4, 196, 388, 580] {
            input[offset] = SYNC_BYTE;
        }
        let mut decoder = ResyncDecoder::new(ResyncConfig::default()).expect("decoder");
        let mut output = Vec::new();

        decoder.push(&input[..565], &mut output).expect("partial");
        assert_eq!(decoder.detected_layout(), None);
        assert!(output.is_empty());

        decoder.push(&input[565..], &mut output).expect("complete");
        assert_eq!(decoder.detected_layout(), Some(PacketLayout::M2ts192));
        assert_eq!(output.len(), 3 * TS_PACKET_SIZE);
    }

    #[test]
    fn later_confirmation_wins_while_an_earlier_larger_layout_is_pending() {
        let mut input = vec![0; 570];
        for offset in [1, 189, 377, 565] {
            input[offset] = SYNC_BYTE;
        }
        let mut decoder = ResyncDecoder::new(ResyncConfig::default()).expect("decoder");
        let mut output = Vec::new();

        decoder.push(&input, &mut output).expect("decode");
        assert_eq!(decoder.detected_layout(), Some(PacketLayout::Ts188));
        assert_eq!(output.len(), 3 * TS_PACKET_SIZE);
    }

    #[test]
    fn detect_order_prefers_the_first_layout_at_equal_offsets() {
        let input = vec![SYNC_BYTE; 613];
        let mut decoder = ResyncDecoder::new(ResyncConfig::default()).expect("decoder");
        let mut output = Vec::new();

        decoder.push(&input, &mut output).expect("decode");
        assert_eq!(decoder.detected_layout(), Some(PacketLayout::Ts188));
        assert_eq!(output.len(), 3 * TS_PACKET_SIZE);
    }

    #[test]
    fn stall_then_reset_clears_pending_search_and_recovers() {
        let layout = RecordLayout::new(4096, 0).expect("layout");
        let minimum = layout.confirmation_bytes();
        let config = RecordResyncConfig {
            max_buffer_size: minimum,
            ..RecordResyncConfig::new(4096, 0).expect("config")
        };
        let mut decoder = ResyncDecoder::new_record(config).expect("decoder");
        let mut output = Vec::new();

        assert_eq!(
            decoder.push(&vec![0; minimum * 2], &mut output),
            Err(ResyncError::Stalled {
                max_buffer_size: minimum,
            })
        );
        assert!(decoder.is_stalled());
        assert_eq!(decoder.buffered_len(), minimum);
        assert!(output.is_empty());

        decoder.reset();
        assert!(!decoder.is_stalled());
        assert_eq!(decoder.buffered_len(), 0);

        decoder
            .push(&stream(layout, 0..4), &mut output)
            .expect("recover");
        assert_eq!(output.len(), 4 * TS_PACKET_SIZE);
    }

    #[test]
    fn incremental_search_matches_full_scan_reference_for_every_prefix() {
        let selections = [
            LayoutSelection::Detect,
            LayoutSelection::Standard(PacketLayout::Ts188),
            LayoutSelection::Standard(PacketLayout::M2ts192),
            LayoutSelection::Standard(PacketLayout::Rs204),
            LayoutSelection::Record(RecordLayout::new(208, 4).expect("layout")),
        ];
        for input in search_inputs() {
            for layouts in selections {
                let mut decoder =
                    ResyncDecoder::from_parts(layouts, 1 << 20, false, false).expect("decoder");
                for end in 0..=input.len() {
                    decoder.buffer.clear();
                    decoder.buffer.extend_from_slice(&input[..end]);
                    decoder.start = 0;
                    let actual = decoder.find_layout();
                    assert_eq!(
                        actual,
                        reference_find_layout(&input[..end], layouts),
                        "prefix {end} of {} bytes with {layouts:?}",
                        input.len()
                    );
                    if actual.is_some() {
                        decoder.reset_search();
                    }
                }
            }
        }
    }

    fn reference_find_layout(
        bytes: &[u8],
        layouts: LayoutSelection,
    ) -> Option<(usize, DecoderLayout)> {
        for start in 0..bytes.len() {
            match layouts {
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

    fn search_inputs() -> Vec<Vec<u8>> {
        let custom = RecordLayout::new(208, 4).expect("layout");
        let mut mixed = vec![0xAA; 13];
        mixed.extend(stream(custom, 0..4));
        mixed.extend([0; 37]);
        vec![vec![0; 780], vec![SYNC_BYTE; 780], mixed]
    }
}
