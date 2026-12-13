# rustduck

[![License](https://img.shields.io/badge/license-BSD--3--Clause-blue)](#license)
[![Rust](https://img.shields.io/badge/rust-1.85%2B-blue)](#requirements)
[![TSDuck](https://img.shields.io/badge/TSDuck-3.44.x-informational)](#requirements)

[English](README.md) · [简体中文](README_CN.md)

`rustduck` provides safe Rust bindings for [TSDuck](https://tsduck.io/) 3.44.x. It wraps TSDuck plugin chains, in-process 188-byte MPEG-TS memory queues, stream analysis, section tables, and log forwarding behind typed Rust APIs that return `Result` and keep raw native handles internal.

The workspace publishes `rustduck` (public facade), `rustduck-core` (safe implementation), `rustduck-sys` (raw FFI and CXX bridge), and two standalone pure-Rust extension crates (`rustduck-ext-transport-stream` and `rustduck-ext-resync`).

## Requirements

- Rust 1.85 or later (edition 2024).
- TSDuck 3.44.x development headers and shared libraries installed on the build and runtime host.

When TSDuck is installed outside standard system paths, point the build to it with environment variables:

| Variable | Purpose |
| --- | --- |
| `TSDUCK_PREFIX` | TSDuck installation prefix (`include/` and `lib/` or `lib64/`) |
| `TSDUCK_INCLUDE_DIR` | Directory containing TSDuck headers |
| `TSDUCK_LIBRARY_DIR` | Directory containing TSDuck shared libraries |

Setting any of these variables disables fallback lookups via `tsconfig` on `PATH` so headers and libraries come from a single installation. Build paths and `tsconfig` output are checked for control characters, and rpath directories are checked for commas, before Cargo linker directives are emitted.

## Installation

```toml
[dependencies]
rustduck = "1"
```

See the [API documentation on docs.rs](https://docs.rs/rustduck/latest/rustduck/) for a compiled quick-start example.

## Overview

| Capability | API |
| --- | --- |
| Run a TSDuck plugin pipeline | [`TSProcessor`](https://docs.rs/rustduck/latest/rustduck/struct.TSProcessor.html) |
| Switch between multiple inputs | [`InputSwitcher`](https://docs.rs/rustduck/latest/rustduck/struct.InputSwitcher.html) |
| Transfer 188-byte TS packets in-process | `MemoryInput` / `MemoryOutput` |
| Collect service, PID, CA, and bitrate statistics | [`TSAnalyzer`](https://docs.rs/rustduck/latest/rustduck/struct.TSAnalyzer.html) |
| Configure and forward TSDuck logs | [`Report`](https://docs.rs/rustduck/latest/rustduck/struct.Report.html) / `ReportForwarder` |
| Load, inspect, and serialize PSI/SI sections | [`SectionFile`](https://docs.rs/rustduck/latest/rustduck/struct.SectionFile.html) + `DuckContext` |
| Monitor process and host resources | `SystemMonitor` |

### Optional pure-Rust extensions

The extension crates have zero dependency on TSDuck and can be enabled via Cargo features or added directly as dependencies.

| Feature | Default | Module | Scope |
| --- | --- | --- | --- |
| `ext-transport-stream` | off | [`rustduck::ext::transport_stream`](https://docs.rs/rustduck/latest/rustduck/ext/transport_stream/) | Borrowed 188-byte packet parsing, header decoding, and ISO/IEC 13818-1 continuity checks |
| `ext-resync` | off | [`rustduck::ext::resync`](https://docs.rs/rustduck/latest/rustduck/ext/resync/) | Bounded stream resynchronization for 188-, 192-, 204-byte, and custom record layouts (enables `ext-transport-stream`) |

## Threading and lifecycle

- Native owners (`TSProcessor`, `InputSwitcher`, `SystemMonitor`, `TSAnalyzer`, `DuckContext`, `Report`, `SectionFile`) are `!Send + !Sync` and stay on their creating thread.
- `MemoryInput`, `MemoryOutput`, and `AbortToken` are `Send + Sync` and can be shared across threads.
- Calling `AbortToken::request()` from another thread wakes blocked memory queues and requests processor termination. Requests issued before or during `start()` stay effective through startup, while requests after completion or drop are ignored. Waiting and destruction remain on the processor's owning thread.
- `TSProcessor::try_wait()` checks termination status without blocking using an internal native waiter thread.
- When a processor or input switcher terminates cleanly, bound memory inputs close to wake blocked producers while queued output remains readable until drained.
- `SystemMonitor::wait_for_termination()` must be called after `stop()`.
- A host whose `start()` fails after invoking TSDuck enters `HostState::Failed` and cannot be restarted; create a new instance instead.

## Compatibility and constraints

- **TSDuck version**: Only TSDuck 3.44.x is supported. The build script verifies the header major and minor version, and ABI integration tests verify the linked runtime library.
- **Analyzer internals**: TSDuck exposes per-PID and per-service analyzer statistics only through protected members of `ts::TSAnalyzer`. `rustduck-sys` reads them in a version-matched C++ subclass; changes to those fields in future TSDuck releases may require adapter updates.
- **Report forwarding**: TSDuck's callback-report C ABI carries no per-instance user data, so a process has one active forwarding destination at a time. Multiple reports can share it by cloning the same `ReportForwarder`. Callback reports reject `AsyncReportConfig::timed_log`.
- **Native bridge vs raw ABI**: `rustduck-sys::bridge::ffi` handles retain their native reports, contexts, and handlers until dependent objects finish destruction. The raw `tspy*` declarations in `rustduck-sys::raw` require manual caller ownership. Legacy `LogCallback`, `PluginCallback`, and their constructors are deprecated due to an ABI mismatch with TSDuck; use the `Utf16` variants instead.

## Development and references

- API documentation: <https://docs.rs/rustduck>
- Changelog: [CHANGELOG.md](CHANGELOG.md)
- Repository: <https://github.com/CyberKoo/rustduck>
- Contribution and AI workflow rules: [`AGENTS.md`](AGENTS.md) and [`docs/ai/`](docs/ai/)

## License

Licensed under BSD-3-Clause. See [LICENSE](LICENSE). Third-party notices, including TSDuck's BSD 2-Clause license, are listed in [THIRD-PARTY.md](THIRD-PARTY.md).
