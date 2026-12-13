//! Per-PID payload continuity checking.

use std::fmt;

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

impl fmt::Display for ContinuityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "continuity error on PID 0x{:04X}: expected {}, got {}",
            self.pid, self.expected, self.actual
        )
    }
}

impl std::error::Error for ContinuityError {}

#[derive(Clone, Copy, Debug)]
struct PidState {
    counter: u8,
    duplicate_seen: bool,
}

/// Tracks payload continuity counters for all packet identifiers.
#[derive(Debug)]
pub struct ContinuityChecker {
    last: [Option<PidState>; NULL_PID as usize + 1],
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
    /// violates ISO/IEC 13818-1 continuity rules for the same PID.
    ///
    /// Null packets and packets with `transport_error` set are ignored.
    /// Packets with `discontinuity_indicator` reset the PID continuity
    /// baseline, and one consecutive duplicate payload packet is permitted.
    #[must_use]
    pub fn check(&mut self, packet: Packet<'_>) -> Option<ContinuityError> {
        let header = packet.header();
        if header.transport_error || header.pid == NULL_PID {
            return None;
        }

        let slot = &mut self.last[header.pid as usize];
        if packet.discontinuity_indicator() {
            *slot = header.has_payload.then_some(PidState {
                counter: header.continuity_counter,
                duplicate_seen: false,
            });
            return None;
        }

        if !header.has_payload {
            return None;
        }

        let Some(previous) = *slot else {
            *slot = Some(PidState {
                counter: header.continuity_counter,
                duplicate_seen: false,
            });
            return None;
        };

        if header.continuity_counter == previous.counter && !previous.duplicate_seen {
            *slot = Some(PidState {
                counter: previous.counter,
                duplicate_seen: true,
            });
            return None;
        }

        let expected = (previous.counter + 1) & 0x0F;
        *slot = Some(PidState {
            counter: header.continuity_counter,
            duplicate_seen: false,
        });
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

    fn packet_with_discontinuity(pid: u16, counter: u8, control: u8) -> [u8; TS_PACKET_SIZE] {
        let mut bytes = packet(pid, counter, control);
        bytes[4] = 1;
        bytes[5] = 0x80; // discontinuity_indicator = 1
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

    #[test]
    fn honors_discontinuity_indicator_duplicates_and_transport_error() {
        let mut checker = ContinuityChecker::new();
        assert_eq!(
            checker.check(Packet::parse(&packet(1, 5, 1)).unwrap()),
            None
        );

        // One consecutive duplicate payload packet is valid; a second consecutive duplicate fails.
        assert_eq!(
            checker.check(Packet::parse(&packet(1, 5, 1)).unwrap()),
            None
        );
        assert_eq!(
            checker.check(Packet::parse(&packet(1, 5, 1)).unwrap()),
            Some(ContinuityError {
                pid: 1,
                expected: 6,
                actual: 5,
            })
        );

        // Transport-error packets are ignored without corrupting tracked state.
        let mut tei = packet(1, 14, 1);
        tei[1] |= 0x80;
        assert_eq!(checker.check(Packet::parse(&tei).unwrap()), None);
        assert_eq!(
            checker.check(Packet::parse(&packet(1, 6, 1)).unwrap()),
            None
        );

        // Discontinuity indicator with payload resets baseline.
        assert_eq!(
            checker.check(Packet::parse(&packet_with_discontinuity(1, 12, 3)).unwrap()),
            None
        );
        assert_eq!(
            checker.check(Packet::parse(&packet(1, 13, 1)).unwrap()),
            None
        );

        // Adaptation-only discontinuity indicator resets baseline for the next payload packet.
        assert_eq!(
            checker.check(Packet::parse(&packet_with_discontinuity(1, 0, 2)).unwrap()),
            None
        );
        assert_eq!(
            checker.check(Packet::parse(&packet(1, 2, 1)).unwrap()),
            None
        );
    }
}
