# rustduck-ext-resync

Bounded pure-Rust MPEG transport-stream resynchronization. This crate is
independent from TSDuck and from the binding core; it can be used on its own and
depends only on [`rustduck-ext-transport-stream`](https://docs.rs/rustduck-ext-transport-stream).

It recognizes standard 188-byte TS packets, 192-byte M2TS records, 204-byte
Reed-Solomon records, or a validated arbitrary record layout, then emits
normalized 188-byte packets. Layout candidates are checked once when their
confirmation windows complete, keeping unconfirmed search work linear in the
number of examined bytes.

## API

- `ResyncDecoder::new(ResyncConfig)` and
  `ResyncDecoder::new_record(RecordResyncConfig)`
- `ResyncDecoder::push(&mut self, &[u8], &mut Vec<u8>)`, `finish`, `reset`,
  `is_stalled`, `detected_layout`
- `ResyncError::Stalled` when the bounded search buffer fills without a
  synchronization point

## Development

```sh
cargo test -p rustduck-ext-resync
```

No native build. AI development rules:
[Safe Rust and APIs](https://github.com/CyberKoo/rustduck/blob/master/docs/ai/rust.md) ·
[Change workflow](https://github.com/CyberKoo/rustduck/blob/master/docs/ai/workflow.md)

## Third-party notices

This crate is pure Rust and embeds no third-party code. The workspace
[third-party notices](https://github.com/CyberKoo/rustduck/blob/master/THIRD-PARTY.md) cover TSDuck for the binding crates.
