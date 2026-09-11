//! MPEG transport-stream constants.

/// Size of one normalized MPEG transport-stream packet in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// MPEG transport-stream packet identifier used for null packets.
pub const NULL_PID: u16 = 0x1FFF;
