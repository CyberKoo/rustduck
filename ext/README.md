# ext — optional pure-Rust extensions

Independently usable pure-Rust utilities. They are deliberately independent from
the binding core: nothing under `ext/` depends on `crates/rustduck-core` or
`crates/rustduck-sys`, and nothing here links TSDuck.

These crates are outside the workspace `default-members`. The
[`rustduck`](../crates/rustduck/README.md) facade exposes them under
`rustduck::ext` behind Cargo features.

| Crate | Purpose |
| --- | --- |
| [`transport-stream`](transport-stream/README.md) | Borrowed 188-byte transport packet primitives |
| [`resync`](resync/README.md) | Bounded stream resynchronization; depends on `transport-stream` |

Dependencies flow one way: `resync` → `transport-stream`. Adding an extension
means keeping it usable on its own. `rustduck-core` and `rustduck-sys` remain
independent from `ext/`; the `rustduck` facade may use optional feature
dependencies to re-export extension namespaces. See the
[architecture rules](../docs/ai/architecture.md).
