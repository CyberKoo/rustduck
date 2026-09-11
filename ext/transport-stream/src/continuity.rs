//! Per-PID payload continuity checking.

use crate::{NULL_PID, Packet};

/// An observed continuity-counter discontinuity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContinuityError {
    /// The packet identifier whose sequence was discontinuous.
    pub pid: u16,
    /// The expected counter value.
    pub expected: u8,
    /// The received counter value.
    pub actual: u8,
}

/// Tracks payload continuity counters for all packet identifiers.
#[derive(Debug)]
pub struct ContinuityChecker {
    last: [Option<u8>; NULL_PID as usize + 1],
}

impl Default for ContinuityChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl ContinuityChecker {
    /// Creates an empty continuity checker.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last: [None; NULL_PID as usize + 1],
        }
    }

    /// Clears all packet-identifier continuity state.
    pub fn reset(&mut self) {
        self.last.fill(None);
    }

    /// Records a packet and returns a discontinuity when its payload counter
    /// does not follow the previous payload packet for the same PID.
    #[must_use]
    pub fn check(&mut self, packet: Packet<'_>) -> Option<ContinuityError> {
        let header = packet.header();
        if !header.has_payload || header.pid == NULL_PID {
            return None;
        }

        let previous = self.last[header.pid as usize].replace(header.continuity_counter);
        let expected = previous.map(|counter| (counter + 1) & 0x0F)?;
        (expected != header.continuity_counter).then_some(ContinuityError {
            pid: header.pid,
            expected,
            actual: header.continuity_counter,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Packet, TS_PACKET_SIZE};

    fn packet(pid: u16, counter: u8, control: u8) -> [u8; TS_PACKET_SIZE] {
        let mut bytes = [0xFF; TS_PACKET_SIZE];
        bytes[0] = 0x47;
        bytes[1] = ((pid >> 8) as u8) & 0x1F;
        bytes[2] = pid as u8;
        bytes[3] = (control << 4) | counter;
        bytes
    }

    #[test]
    fn ignores_non_payload_and_reports_gaps() {
        let mut checker = ContinuityChecker::new();
        assert_eq!(
            checker.check(Packet::parse(&packet(1, 2, 1)).unwrap()),
            None
        );
        assert_eq!(
            checker.check(Packet::parse(&packet(1, 3, 1)).unwrap()),
            None
        );
        assert_eq!(
            checker.check(Packet::parse(&packet(1, 5, 1)).unwrap()),
            Some(ContinuityError {
                pid: 1,
                expected: 4,
                actual: 5,
            })
        );
        let mut adaptation_only = packet(1, 0, 2);
        adaptation_only[4] = 0;
        assert_eq!(
            checker.check(Packet::parse(&adaptation_only).unwrap()),
            None
        );
    }
}
