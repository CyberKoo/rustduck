//! Borrowed normalized transport-stream packet parsing.

use std::fmt;

use crate::TS_PACKET_SIZE;

/// A validated borrowed view of one normalized 188-byte TS packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet<'a> {
    bytes: &'a [u8; TS_PACKET_SIZE],
}

/// A packet parse failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PacketError {
    /// The packet does not contain exactly 188 bytes.
    InvalidLength { actual: usize },
    /// The first byte is not the MPEG-TS sync byte (`0x47`).
    InvalidSyncByte { actual: u8 },
    /// The adaptation-field control is reserved.
    ReservedAdaptationFieldControl,
    /// The adaptation field extends beyond the packet boundary.
    TruncatedAdaptationField,
}

impl fmt::Display for PacketError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { actual } => {
                write!(
                    formatter,
                    "invalid TS packet length: expected {TS_PACKET_SIZE}, got {actual}"
                )
            }
            Self::InvalidSyncByte { actual } => {
                write!(
                    formatter,
                    "invalid TS sync byte: expected 0x47, got 0x{actual:02X}"
                )
            }
            Self::ReservedAdaptationFieldControl => {
                formatter.write_str("reserved adaptation-field control value 0")
            }
            Self::TruncatedAdaptationField => {
                formatter.write_str("adaptation field exceeds valid TS packet layout")
            }
        }
    }
}

impl std::error::Error for PacketError {}

/// Header fields decoded from a [`Packet`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PacketHeader {
    /// Packet identifier, in the inclusive range `0x0000..=0x1FFF`.
    pub pid: u16,
    /// The transport-error indicator.
    pub transport_error: bool,
    /// Whether this packet begins a payload unit.
    pub payload_unit_start: bool,
    /// The transport-priority indicator.
    pub transport_priority: bool,
    /// The scrambling-control value (`0` means clear).
    pub scrambling_control: u8,
    /// The four-bit continuity counter.
    pub continuity_counter: u8,
    /// Whether the packet has an adaptation field.
    pub has_adaptation_field: bool,
    /// Whether the packet has payload bytes.
    pub has_payload: bool,
}

impl<'a> Packet<'a> {
    /// Parses one normalized 188-byte TS packet.
    ///
    /// # Errors
    ///
    /// Returns an error when `bytes` is not a valid packet layout.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, PacketError> {
        let bytes: &'a [u8; TS_PACKET_SIZE] =
            bytes.try_into().map_err(|_| PacketError::InvalidLength {
                actual: bytes.len(),
            })?;
        if bytes[0] != 0x47 {
            return Err(PacketError::InvalidSyncByte { actual: bytes[0] });
        }

        let control = (bytes[3] >> 4) & 0x03;
        if control == 0 {
            return Err(PacketError::ReservedAdaptationFieldControl);
        }
        if control & 0b10 != 0 {
            let max_adaptation_length = if control & 0b01 != 0 {
                // ISO/IEC 13818-1 §2.4.3.5: adaptation + payload requires at
                // least one payload byte (`adaptation_field_length <= 182`).
                TS_PACKET_SIZE - 6
            } else {
                TS_PACKET_SIZE - 5
            };
            if (bytes[4] as usize) > max_adaptation_length {
                return Err(PacketError::TruncatedAdaptationField);
            }
        }
        Ok(Self { bytes })
    }

    /// Returns the decoded transport-stream header.
    #[must_use]
    pub fn header(self) -> PacketHeader {
        let control = (self.bytes[3] >> 4) & 0x03;
        PacketHeader {
            pid: ((u16::from(self.bytes[1] & 0x1F)) << 8) | u16::from(self.bytes[2]),
            transport_error: self.bytes[1] & 0x80 != 0,
            payload_unit_start: self.bytes[1] & 0x40 != 0,
            transport_priority: self.bytes[1] & 0x20 != 0,
            scrambling_control: self.bytes[3] >> 6,
            continuity_counter: self.bytes[3] & 0x0F,
            has_adaptation_field: control & 0b10 != 0,
            has_payload: control & 0b01 != 0,
        }
    }

    /// Returns the adaptation-field bytes excluding its length byte.
    #[must_use]
    pub fn adaptation_field(self) -> Option<&'a [u8]> {
        self.header().has_adaptation_field.then(|| {
            let size = self.bytes[4] as usize;
            &self.bytes[5..5 + size]
        })
    }

    /// Returns whether the adaptation-field discontinuity indicator is set.
    #[must_use]
    pub fn discontinuity_indicator(self) -> bool {
        self.adaptation_field()
            .and_then(|field| field.first())
            .is_some_and(|flags| flags & 0x80 != 0)
    }

    /// Returns the payload bytes, excluding the header and adaptation field.
    #[must_use]
    pub fn payload(self) -> Option<&'a [u8]> {
        if !self.header().has_payload {
            return None;
        }
        let offset = if self.header().has_adaptation_field {
            5 + self.bytes[4] as usize
        } else {
            4
        };
        Some(&self.bytes[offset..])
    }

    /// Returns the original normalized packet bytes.
    #[must_use]
    pub fn as_bytes(self) -> &'a [u8; TS_PACKET_SIZE] {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(pid: u16, counter: u8, control: u8) -> [u8; TS_PACKET_SIZE] {
        let mut bytes = [0xFF; TS_PACKET_SIZE];
        bytes[0] = 0x47;
        bytes[1] = ((pid >> 8) as u8) & 0x1F;
        bytes[2] = pid as u8;
        bytes[3] = (control << 4) | counter;
        bytes
    }

    #[test]
    fn parses_header_payload_and_adaptation_field() {
        let mut bytes = packet(0x100, 7, 3);
        bytes[4] = 2;
        bytes[5..7].copy_from_slice(&[0xAB, 0xCD]);
        let packet = Packet::parse(&bytes).unwrap();

        assert_eq!(packet.header().pid, 0x100);
        assert_eq!(packet.header().continuity_counter, 7);
        assert_eq!(packet.adaptation_field(), Some(&[0xAB, 0xCD][..]));
        assert_eq!(packet.payload(), Some(&bytes[7..]));
    }

    #[test]
    fn rejects_invalid_packet_layouts() {
        assert_eq!(
            Packet::parse(&[]),
            Err(PacketError::InvalidLength { actual: 0 })
        );
        let mut bytes = [0; TS_PACKET_SIZE];
        assert_eq!(
            Packet::parse(&bytes),
            Err(PacketError::InvalidSyncByte { actual: 0 })
        );
        bytes[0] = 0x47;
        assert_eq!(
            Packet::parse(&bytes),
            Err(PacketError::ReservedAdaptationFieldControl)
        );
        bytes[3] = 0x20;
        bytes[4] = 184;
        assert_eq!(
            Packet::parse(&bytes),
            Err(PacketError::TruncatedAdaptationField)
        );
        // Adaptation + payload (control = 0b11) with length 183 leaves zero payload bytes.
        bytes[3] = 0x30;
        bytes[4] = 183;
        assert_eq!(
            Packet::parse(&bytes),
            Err(PacketError::TruncatedAdaptationField)
        );
        bytes[4] = 182;
        let parsed = Packet::parse(&bytes).expect("182-byte adaptation leaves 1 payload byte");
        assert_eq!(parsed.payload().map(<[u8]>::len), Some(1));
    }
}
