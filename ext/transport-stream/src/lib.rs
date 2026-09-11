//! Pure Rust MPEG transport-stream packet primitives.
//!
//! This crate is an extension, not a TSDuck ABI binding. It borrows packets
//! only for the duration of parsing and does not retain caller buffers.

mod constants;
mod continuity;
mod packet;

pub use constants::{NULL_PID, TS_PACKET_SIZE};
pub use continuity::{ContinuityChecker, ContinuityError};
pub use packet::{Packet, PacketError, PacketHeader};
