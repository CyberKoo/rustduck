# rustduck-ext-transport-stream

Pure-Rust MPEG transport-stream packet primitives. The crate has no dependencies and does not depend on TSDuck or on the binding core; it can be used on its own.

It parses a borrowed normalized 188-byte packet and decodes its header, and it tracks per-PID payload continuity according to ISO/IEC 13818-1 (including discontinuity indicators, a single consecutive duplicate packet, and transport-error filtering). A parse borrows the caller's buffer only for its lifetime and retains nothing.

## API

- `Packet::parse(&[u8]) -> Result<Packet, PacketError>`
- `Packet::header() -> PacketHeader`, `adaptation_field()`, `discontinuity_indicator()`, `payload()`, `as_bytes()`
- `ContinuityChecker::check(Packet) -> Option<ContinuityError>`
- `PacketError` and `ContinuityError` implement `Display` and `std::error::Error`
- `TS_PACKET_SIZE`, `NULL_PID`

## Development

```sh
cargo test -p rustduck-ext-transport-stream
```

No native build. AI development rules: [Safe Rust and APIs](https://github.com/CyberKoo/rustduck/blob/master/docs/ai/rust.md) · [Change workflow](https://github.com/CyberKoo/rustduck/blob/master/docs/ai/workflow.md)

## Third-party notices

This crate is pure Rust and embeds no third-party code. The workspace [third-party notices](https://github.com/CyberKoo/rustduck/blob/master/THIRD-PARTY.md) cover TSDuck for the binding crates.
