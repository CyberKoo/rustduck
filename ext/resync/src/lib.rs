//! Bounded streaming MPEG transport-stream resynchronization.
//!
//! This crate is an independent, pure-Rust implementation. It does not depend on
//! TSDuck or on the binding core, has no native dependency, and can be used on its
//! own. It recognizes standard 188-byte TS packets, 192-byte M2TS records,
//! 204-byte Reed-Solomon records, or a validated arbitrary record layout, then
//! emits normalized 188-byte packets.

mod config;
mod decoder;
mod layout;

pub use config::{
    ConfigError, DEFAULT_MAX_BUFFER_SIZE, RecordResyncConfig, ResyncConfig, ResyncError,
};
pub use decoder::ResyncDecoder;
pub use layout::{PacketLayout, RecordLayout, RecordLayoutError};
