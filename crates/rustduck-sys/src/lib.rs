//! Low-level bindings to the native `tspy*` C ABI used by TSDuck's Python API.
//!
//! This crate reuses TSDuck's stable C-facing Python integration surface from
//! Rust and does not embed or depend on a Python runtime. [`raw`] is an unsafe
//! escape hatch for advanced callers. It exposes the official `tspy*` ABI
//! directly and does not provide the exception, ownership, lifecycle, or
//! callback guarantees of the `rustduck-core` safe implementation re-exported
//! by the `rustduck` facade.

/// Raw declarations, including ABI-correct UTF-16 callbacks and deprecated legacy contracts.
pub mod raw;

/// The sole CXX bridge declaration module.
pub mod bridge;

pub use raw::{TSDUCK_HEADER_VERSION_MAJOR, TSDUCK_HEADER_VERSION_MINOR};
