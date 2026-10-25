# Changelog

All notable release contents of rustduck are documented in this file.

## [1.1.0] - 2026-10-25

### Added

- `LogCallbackUtf16`, `PluginCallbackUtf16`, `UChar`, and the corresponding
  `tspyNewPy*Utf16` constructors expose TSDuck's actual callback ABI. Integration
  tests exercise these declarations against the installed TSDuck library.
- `Standards::ALL` and `Standards::all()` expose every defined standards bit.
  `Error::ResourceExhausted` reports bounded process-resource exhaustion.
- Manifest lints, stable formatting and Clippy checks, CI, and a Rust 1.85 check
  enforce the existing safety and compatibility contracts.

### Fixed

- Native bridge owners retain reports, contexts, and registered handlers until
  dependent destruction completes, preserving safe calls when upstream bridge
  handles are dropped first. Asynchronous report shutdown follows the last
  dependent owner, and native construction failures release retained resources.
- Processor abort tokens wake blocked memory-input and memory-output callbacks,
  including input callbacks reached during startup. Completed orderly termination
  waits detach queues so later requests preserve output available for draining.
- Native log and plugin callbacks now use TSDuck's UTF-16 pointer types, and log
  callbacks return a null pointer through the expected `void*` return channel.
- Build selection paths and `tsconfig` values reject control characters before
  the build emits line-based Cargo directives.
- The native analyzer rejects non-finite and negative bitrate hints at the
  conversion point for every supported `BitRate` representation.
- Native writeback error reporters contain Rust panics before returning to C++.
- Resynchronization checks each layout candidate once when its confirmation
  window completes, keeping search work linear for unconfirmed input. Compaction
  also remains linear for synchronized input.
- `Standards` complement results retain defined bits only. Raw argument `Debug`
  output redacts native addresses, and event-code allocation has a finite bound.

### Deprecated

- `LogCallback`, `PluginCallback`, `tspyNewPySyncReport`,
  `tspyNewPyAsyncReport`, and `tspyNewPyPluginEventHandler` retain their legacy
  declarations and are deprecated. Their callback declarations differ from
  TSDuck's ABI and can cause undefined behavior. Migrate to the `Utf16` callback
  types and constructors; the legacy declarations retain this risk.

### Compatibility

- The safe bridge, core, and facade keep their 1.0.0 signatures and calling
  conventions. Rust 1.85 and TSDuck 3.44.x remain supported. Legacy raw callback
  APIs keep their signatures for source migration and carry the warning above.

## [1.0.0] - 2026-09-11

Initial stable release of rustduck for TSDuck 3.44.x.

### Added

#### Binding foundation

- Safe Rust bindings for TSDuck 3.44.x.
- `rustduck-sys` binds the native `tspy*` C ABI used by TSDuck's Python API
  without embedding or depending on a Python runtime.
- `DuckContext` standards configuration and `SectionFile` binary, XML, and JSON
  section/table operations.
- Host resource monitoring through `SystemMonitor`.

#### Processing and input

- Typed configuration and lifecycle APIs for TSDuck processor plugin chains:
  `TSProcessor`, `ProcessorConfig`, native plugin options, memory endpoints,
  request-only cross-thread `AbortToken`, and owner-thread termination polling.
- Typed input switching through `InputSwitcher` and its native or memory-backed
  input/output configuration.
- Bounded in-process 188-byte MPEG-TS memory endpoints:
  `MemoryInput` and `MemoryOutput`, backpressure or drop policy, close/abort
  lifecycle, shared receive buffers, and explicit queue/callback failures.

#### Analysis

- Transport-stream analysis through `TSAnalyzer`, including packet/PID/service
  statistics, bitrate information, scrambling state, and CA descriptors.
  `TSAnalyzer::set_bitrate_hint()` and `BitRateConfidence` supply a typed
  transport-stream bitrate hint in bits per second over 188-byte packets.
  `BitRateConfidence::Override` takes precedence over TSDuck's PCR-derived
  estimate; negative or non-finite hints return `InvalidArgument`.

#### Reporting

- TSDuck report ownership through `Report`, `AsyncReportConfig`, null/stderr
  reports, asynchronous reports, and typed severity filtering.
- Native diagnostic forwarding through `ReportForwarder` and
  `Report::asynchronous_with_forwarder`. Callbacks receive decoded messages and
  validated `Severity` values; callback panics are contained and observable via
  `ReportForwarder::take_error()`.

#### Optional pure-Rust extensions

- `ext-transport-stream` provides borrowed 188-byte packet parsing, header
  access, and payload-continuity checking.
- `ext-resync` provides bounded fragmented-stream synchronization for standard
  188-, 192-, and 204-byte records and validated arbitrary record layouts through
  `RecordResyncConfig` and `ResyncDecoder::new_record`. Custom layouts support
  records such as 208 bytes with a four-byte prefix, normalize to 188-byte TS
  packets by default, optionally preserve full records, expose bounded-search
  exhaustion with `is_stalled()`, and report custom-layout synchronization loss
  when recovery is disabled.

### Behavioral contracts

- All recoverable safe API failures return `Result`; native exceptions are
  caught at the FFI boundary.
- Native TSDuck owners are bound to their creating thread. Memory endpoints and
  `AbortToken::request()` are the supported cross-thread operations.
- Queue capacity and submitted payloads must be non-zero multiples of
  `TS_PACKET_SIZE` (188 bytes).
- `ReportForwarder` callbacks can run on a TSDuck worker or producer thread;
  they must remain bounded and non-blocking.
- TSDuck's callback-report ABI has no per-report userdata. A process has one
  forwarding destination; several reports can share it by cloning the same
  `ReportForwarder`. Callback reports reject `AsyncReportConfig::timed_log`.
- Resync search storage is bounded. `finish` discards incomplete trailing input
  instead of creating a partial transport-stream packet.
- `TSAnalyzer` has an explicit failure lifecycle: a failed reset makes the
  analyzer unavailable and later operations return `InvalidState`.

### Documentation

- Rewrote `README.md` and `README_CN.md` as a concise front page with a quick
  start, project status and scope, a Cargo feature table, and links to the API
  reference, changelog, and repository. Detailed semantics live in the API
  documentation.
- Documented the independent pure-Rust architecture of the `ext-*` crates.
- Added build, layout, and development guidance to per-directory and per-crate
  README files under `crates/` and `ext/`, and linked each package's `readme`
  metadata to its file.
- Made every published package self-contained with its license text and stable
  repository links, and enabled docs.rs builds without a local TSDuck install.

### Verification

- Native report-forwarding coverage verifies callback delivery, callback panic
  containment, shared process-wide destination routing, and cleanup after
  asynchronous termination.
- Resynchronization coverage verifies fragmented standard and 208/4 layouts,
  normalized and preserved output, bounded stalls, invalid layouts, incomplete
  EOF tails, synchronization loss, and recovery.
- Native analyzer coverage verifies reset behavior and cleanup of PMT
  conditional-access descriptor state.

### Compatibility

- Rust 1.85 or later.
- Installed TSDuck 3.44.x development headers and runtime library.
