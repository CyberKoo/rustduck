//! Private native-callback installation and protocol routing.
//!
//! Raw pointer validation and event writeback remain in `rustduck-sys`; this
//! module receives owned Rust views, validates the protocol, and routes only
//! typed memory endpoints.

mod protocol;
mod route;

pub(crate) use route::install_dispatcher;
