# rustduck

[![License](https://img.shields.io/badge/license-BSD--3--Clause-blue)](#license)
[![Rust](https://img.shields.io/badge/rust-1.85%2B-blue)](#requirements)
[![TSDuck](https://img.shields.io/badge/TSDuck-3.44.x-informational)](#requirements)

Call [TSDuck](https://tsduck.io/) 3.44 from Rust: build TSDuck plugin chains,
exchange 188-byte TS packets in-process through bounded queues, and analyze a
transport stream. Every fallible operation returns `Result`; plugin event codes
are handled by the binding, and no raw TSDuck handle is exposed to callers.

[English](README.md) · [简体中文](README_CN.md)

## Status and scope

- **1.1.0** — a safe Rust API over version-matched TSDuck 3.44.x native adapters,
  published as the `rustduck` facade, `rustduck-core`, `rustduck-sys`, and two
  independently usable `rustduck-ext-*` crates.
- This is a **binding**, not a pure-Rust reimplementation. TSDuck 3.44.x must be
  installed to build, and its shared library must load at run time.
- The Rust API and the snapshot models are stable; the native dependency behind
  them is not. See [Stability and limitations](#stability-and-limitations).

## AI-assisted development

This project uses AI coding assistants as part of its development workflow.
AI-assisted changes follow the rules in [`AGENTS.md`](AGENTS.md) and
[`docs/ai/`](docs/ai/), covering architecture, native-safety boundaries,
testing, and release policy.

## Requirements

- Rust 1.85 or later, edition 2024.
- TSDuck 3.44.x with development headers and the runtime library. The build links
  against the local installation.

When TSDuck is not installed under a standard prefix:

| Variable             | Purpose                                   |
| -------------------- | ----------------------------------------- |
| `TSDUCK_PREFIX`      | TSDuck installation prefix                |
| `TSDUCK_INCLUDE_DIR` | Directory containing the TSDuck headers   |
| `TSDUCK_LIBRARY_DIR` | Directory containing the TSDuck libraries |

Build-selection paths and `tsconfig` values reject control characters before
Cargo directives are emitted. Callback integration tests run against the
installed TSDuck library.

## Installation

```toml
[dependencies]
rustduck = "1"
```

## Quick start

The [`rustduck` API reference](https://docs.rs/rustduck/latest/rustduck/) contains
a compiled quick-start example that analyzes 188-byte transport-stream packets.

## Capabilities

| Purpose                                                   | Type                           |
| --------------------------------------------------------- | ------------------------------ |
| Run a TSDuck plugin chain                                 | `TSProcessor`                  |
| Switch the active input                                   | `InputSwitcher`                |
| Exchange 188-byte TS packets in-process                   | `MemoryInput` / `MemoryOutput` |
| Report services, PIDs, CA descriptors, and bitrates       | `TSAnalyzer`                   |
| Emit and forward TSDuck log output                        | `Report` / `ReportForwarder`   |
| Read and write sections and tables                        | `SectionFile` + `DuckContext`  |
| Monitor host resource usage                               | `SystemMonitor`                |
| Parse one 188-byte packet                                 | `ext-transport-stream`         |
| Recover synchronization from 188 / 192 / 204-byte streams | `ext-resync`                   |

## Cargo features

| Feature                | Default | Enables                                                                                                    |
| ---------------------- | ------- | ---------------------------------------------------------------------------------------------------------- |
| `ext-transport-stream` | no      | Borrowed 188-byte packet parsing, header access, and continuity checks (`rustduck::ext::transport_stream`) |
| `ext-resync`           | no      | Bounded stream resynchronization; also enables `ext-transport-stream` (`rustduck::ext::resync`)            |

## Usage guides

- [Processor and memory endpoints](https://docs.rs/rustduck/latest/rustduck/struct.TSProcessor.html)
- [Transport-stream analyzer](https://docs.rs/rustduck/latest/rustduck/struct.TSAnalyzer.html)
- [Reports and diagnostic forwarding](https://docs.rs/rustduck/latest/rustduck/struct.Report.html)
- [Sections and tables](https://docs.rs/rustduck/latest/rustduck/struct.SectionFile.html)
- [Packet parsing](https://docs.rs/rustduck/latest/rustduck/ext/transport_stream/)
- [Stream resynchronization](https://docs.rs/rustduck/latest/rustduck/ext/resync/)

The extension crates are independent pure-Rust implementations. Enable one with
the matching facade feature, or depend on its package directly.

## Threading and lifecycle

- `TSProcessor`, `InputSwitcher`, `SystemMonitor`, `TSAnalyzer`, `DuckContext`,
  `Report`, and `SectionFile` are `!Send + !Sync` and stay on their creating
  thread.
- Memory endpoints are the exception: they are `Send + Sync` and may move between
  threads.
- To stop a running processor from another thread, clone `abort_token()` and call
  `request()`. Waiting and destruction remain on the creating thread; a `request()`
  aborts bound memory queues to wake blocked callbacks and callers. After
  orderly termination waiting completes, queued output remains available for draining;
  requests after destruction are no-ops.
- If `start` fails after reaching TSDuck, the host is `Failed` and cannot be
  reused; construct a new one.

## Stability and limitations

- `rustduck-sys::bridge::ffi` owners retain their native reports, contexts,
  and registered handlers through dependent destruction. The raw `tspy*` ABI
  retains its caller-managed ownership requirements.
- Legacy raw `LogCallback`, `PluginCallback`, and their constructors are
  deprecated because their declarations differ from TSDuck's ABI and can cause
  undefined behavior. Use the `Utf16` callback types and constructors. The safe
  bridge uses the corrected native callback contracts.

- Only TSDuck 3.44.x is supported. The build validates the header major/minor,
  and the repository ABI integration test validates the linked runtime
  major/minor. Patch versions remain compatible by policy rather than an exact
  equality check.
- The analyzer has no stable TSDuck public API behind it: statistics are read from
  TSDuck's documented protected subclass state through a version-matched adapter.
  A TSDuck change to those fields can break the build or change reported values.
  See [`TSAnalyzer`](https://docs.rs/rustduck/latest/rustduck/struct.TSAnalyzer.html).
- TSDuck's callback-report ABI has no per-report userdata, so a process has one
  forwarding destination. Several reports may share it by cloning the same
  `ReportForwarder`; callback reports reject `AsyncReportConfig::timed_log`.

## Documentation

- API reference: <https://docs.rs/rustduck>
- Changelog: [CHANGELOG.md](CHANGELOG.md)
- Repository: <https://github.com/CyberKoo/rustduck>
- 简体中文: [README_CN.md](README_CN.md)

## License

BSD-3-Clause. See [LICENSE](LICENSE). Third-party notices, including TSDuck's
BSD 2-Clause License, are in [THIRD-PARTY.md](THIRD-PARTY.md).
