//! Supported transport-stream record layouts.

use std::fmt;

use rustduck_ext_transport_stream::TS_PACKET_SIZE;

pub(crate) const M2TS_PACKET_SIZE: usize = 192;
pub(crate) const RS204_PACKET_SIZE: usize = 204;
pub(crate) const M2TS_HEADER_SIZE: usize = 4;
const CONFIRMATION_PACKETS: usize = 4;

/// A validated transport-stream record layout.
///
/// `record_size` is the complete record width and `header_size` is the number
/// of prefix bytes before the 188-byte TS packet's sync byte. Bytes after that
/// packet are treated as a record trailer. For example, a 208-byte record with
/// a four-byte prefix is `RecordLayout::new(208, 4)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordLayout {
    record_size: usize,
    header_size: usize,
    confirmation_bytes: usize,
}

impl RecordLayout {
    /// Validates a record width and prefix size.
    ///
    /// # Errors
    ///
    /// Returns [`RecordLayoutError::RecordTooSmall`] when a full 188-byte TS
    /// packet cannot start at `header_size`, or [`RecordLayoutError::TooLarge`]
    /// when the four-record synchronization confirmation would overflow.
    pub fn new(record_size: usize, header_size: usize) -> Result<Self, RecordLayoutError> {
        let Some(minimum_record_size) = header_size.checked_add(TS_PACKET_SIZE) else {
            return Err(RecordLayoutError::TooLarge {
                record_size,
                header_size,
            });
        };
        if record_size < minimum_record_size {
            return Err(RecordLayoutError::RecordTooSmall {
                record_size,
                header_size,
                minimum_record_size,
            });
        }
        let Some(confirmation_bytes) = record_size
            .checked_mul(CONFIRMATION_PACKETS - 1)
            .and_then(|bytes| bytes.checked_add(header_size))
            .and_then(|bytes| bytes.checked_add(1))
        else {
            return Err(RecordLayoutError::TooLarge {
                record_size,
                header_size,
            });
        };

        Ok(Self {
            record_size,
            header_size,
            confirmation_bytes,
        })
    }

    /// Returns the complete record width in bytes.
    #[must_use]
    pub const fn record_size(self) -> usize {
        self.record_size
    }

    /// Returns the prefix width before the TS sync byte in bytes.
    #[must_use]
    pub const fn header_size(self) -> usize {
        self.header_size
    }

    pub(crate) const fn confirmation_bytes(self) -> usize {
        self.confirmation_bytes
    }
}

/// An invalid arbitrary record layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordLayoutError {
    /// A complete 188-byte packet cannot fit after the configured prefix.
    RecordTooSmall {
        /// Complete record width in bytes.
        record_size: usize,
        /// Prefix width before the sync byte in bytes.
        header_size: usize,
        /// Smallest valid complete record width in bytes.
        minimum_record_size: usize,
    },
    /// The layout is too large for bounded synchronization arithmetic.
    TooLarge {
        /// Complete record width in bytes.
        record_size: usize,
        /// Prefix width before the sync byte in bytes.
        header_size: usize,
    },
}

impl fmt::Display for RecordLayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RecordTooSmall {
                record_size,
                header_size,
                minimum_record_size,
            } => write!(
                formatter,
                "record size {record_size} is too small for a {header_size}-byte header; need at least {minimum_record_size} bytes"
            ),
            Self::TooLarge {
                record_size,
                header_size,
            } => write!(
                formatter,
                "record size {record_size} and header size {header_size} overflow synchronization bounds"
            ),
        }
    }
}

impl std::error::Error for RecordLayoutError {}

/// Packet record layout accepted by [`crate::ResyncDecoder`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PacketLayout {
    /// Detect a supported layout from incoming data.
    #[default]
    Detect,
    /// Normalized 188-byte TS packets.
    Ts188,
    /// 192-byte M2TS records with a four-byte prefix.
    M2ts192,
    /// 204-byte packets with a 16-byte trailer.
    Rs204,
}

impl PacketLayout {
    pub(crate) const fn record_layout(self) -> Option<RecordLayout> {
        match self {
            Self::Detect => None,
            Self::Ts188 => Some(standard_layout(TS_PACKET_SIZE, 0)),
            Self::M2ts192 => Some(standard_layout(M2TS_PACKET_SIZE, M2TS_HEADER_SIZE)),
            Self::Rs204 => Some(standard_layout(RS204_PACKET_SIZE, 0)),
        }
    }
}

const fn standard_layout(record_size: usize, header_size: usize) -> RecordLayout {
    RecordLayout {
        record_size,
        header_size,
        confirmation_bytes: header_size + (CONFIRMATION_PACKETS - 1) * record_size + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_208_byte_record_with_a_four_byte_header() {
        let layout = RecordLayout::new(208, 4).expect("layout");
        assert_eq!(layout.record_size(), 208);
        assert_eq!(layout.header_size(), 4);
        assert_eq!(layout.confirmation_bytes(), 629);
    }

    #[test]
    fn standard_layouts_preserve_documented_record_widths() {
        assert_eq!(
            PacketLayout::M2ts192
                .record_layout()
                .expect("standard layout")
                .record_size(),
            M2TS_PACKET_SIZE
        );
        assert_eq!(
            PacketLayout::Rs204
                .record_layout()
                .expect("standard layout")
                .record_size(),
            RS204_PACKET_SIZE
        );
    }

    #[test]
    fn rejects_layouts_without_a_complete_ts_packet() {
        assert_eq!(
            RecordLayout::new(191, 4),
            Err(RecordLayoutError::RecordTooSmall {
                record_size: 191,
                header_size: 4,
                minimum_record_size: 192,
            })
        );
    }
}
