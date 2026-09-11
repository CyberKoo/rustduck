//! Borrowed normalized transport-stream packet parsing.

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
        if control & 0b10 != 0 && 5usize.saturating_add(bytes[4] as usize) > TS_PACKET_SIZE {
            return Err(PacketError::TruncatedAdaptationField);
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
    }
}
