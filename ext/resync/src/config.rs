//! Decoder configuration and validation errors.

use std::fmt;

use crate::{PacketLayout, RecordLayout, RecordLayoutError};

/// Default maximum bytes retained while searching for synchronization.
pub const DEFAULT_MAX_BUFFER_SIZE: usize = 1024 * 1024;

/// Decoder construction options for standard TSDuck record layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResyncConfig {
    /// The accepted layout, or [`PacketLayout::Detect`].
    pub layout: PacketLayout,
    /// Maximum bytes retained while searching for packet synchronization.
    pub max_buffer_size: usize,
    /// Whether to search for a new synchronization point after a locked layout
    /// loses synchronization. When false, loss of synchronization is an error.
    pub continue_sync: bool,
}

impl Default for ResyncConfig {
    fn default() -> Self {
        Self {
            layout: PacketLayout::Detect,
            max_buffer_size: DEFAULT_MAX_BUFFER_SIZE,
            continue_sync: false,
        }
    }
}

/// Decoder construction options for an arbitrary validated record layout.
///
/// The decoder emits normalized 188-byte TS packets by default. Set
/// [`Self::keep_record_size`] to preserve each complete input record, including
/// its prefix and trailer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordResyncConfig {
    /// Validated complete record width and prefix layout.
    pub layout: RecordLayout,
    /// Maximum bytes retained while searching for packet synchronization.
    pub max_buffer_size: usize,
    /// Whether to search for a new synchronization point after a locked layout
    /// loses synchronization. When false, loss of synchronization is an error.
    pub continue_sync: bool,
    /// Preserve complete input records instead of normalizing output to
    /// 188-byte TS packets.
    pub keep_record_size: bool,
}

impl RecordResyncConfig {
    /// Validates an arbitrary record layout and creates its decoder options.
    ///
    /// # Errors
    ///
    /// Returns the validation failure from [`RecordLayout::new`].
    pub fn new(record_size: usize, header_size: usize) -> Result<Self, RecordLayoutError> {
        Ok(Self {
            layout: RecordLayout::new(record_size, header_size)?,
            max_buffer_size: DEFAULT_MAX_BUFFER_SIZE,
            continue_sync: false,
            keep_record_size: false,
        })
    }

    /// Returns the validated record layout.
    #[must_use]
    pub const fn layout(self) -> RecordLayout {
        self.layout
    }
}

/// A decoder configuration error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// The search buffer cannot hold enough data to confirm a packet layout.
    BufferTooSmall { minimum: usize, actual: usize },
}

/// A recoverable streaming resynchronization failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResyncError {
    /// No synchronization point was found before the bounded search buffer
    /// filled. The caller should fail or restart its input source.
    Stalled { max_buffer_size: usize },
    /// A confirmed standard layout no longer had a sync byte at the next
    /// record.
    LostSynchronization { layout: PacketLayout },
    /// A confirmed arbitrary record layout no longer had a sync byte at the
    /// next record.
    LostRecordSynchronization {
        /// Complete record width in bytes.
        record_size: usize,
        /// Prefix width before the expected TS sync byte in bytes.
        header_size: usize,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooSmall { minimum, actual } => write!(
                formatter,
                "resynchronization buffer is too small: need at least {minimum} bytes, got {actual}"
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

impl fmt::Display for ResyncError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stalled { max_buffer_size } => write!(
                formatter,
                "no transport-stream synchronization point within {max_buffer_size} bytes"
            ),
            Self::LostSynchronization { layout } => {
                write!(formatter, "lost synchronization for {layout:?} records")
            }
            Self::LostRecordSynchronization {
                record_size,
                header_size,
            } => write!(
                formatter,
                "lost synchronization for {record_size}-byte records with a {header_size}-byte header"
            ),
        }
    }
}

impl std::error::Error for ResyncError {}
