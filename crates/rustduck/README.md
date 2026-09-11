# rustduck

The public facade. It re-exports the safe API from
[`rustduck-core`](https://docs.rs/rustduck-core) and exposes optional pure-Rust
extensions under `rustduck::ext` behind Cargo features.

```toml
[dependencies]
rustduck = "1"
```

The facade owns no native state, callback route, or validation policy. Keep it a
re-export surface and add behavior to `rustduck-core` instead. See the
[architecture rules](https://github.com/CyberKoo/rustduck/blob/master/docs/ai/architecture.md).

## Cargo features

| Feature                | Enables                                                      |
| ---------------------- | ------------------------------------------------------------ |
| `ext-transport-stream` | `rustduck::ext::transport_stream`                            |
| `ext-resync`           | `rustduck::ext::resync`; also enables `ext-transport-stream` |

## Links

- Usage, quick start, and examples: [root README](https://github.com/CyberKoo/rustduck/blob/master/README.md) ·
  [简体中文](https://github.com/CyberKoo/rustduck/blob/master/README_CN.md)
- API reference: <https://docs.rs/rustduck>
- Changelog: [CHANGELOG.md](https://github.com/CyberKoo/rustduck/blob/master/CHANGELOG.md)
- Third-party notices: [THIRD-PARTY.md](https://github.com/CyberKoo/rustduck/blob/master/THIRD-PARTY.md)
