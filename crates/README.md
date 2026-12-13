# crates — binding core

This directory contains the binding core only. Optional capabilities live in [`ext/`](../ext/README.md).

| Crate | Layer | Purpose |
| --- | --- | --- |
| [`rustduck-sys`](rustduck-sys/README.md) | Native boundary | Raw bindings to the `tspy*` C ABI used by TSDuck's Python API, the single CXX bridge, version-matched native adapters |
| [`rustduck-core`](rustduck-core/README.md) | Safe implementation | Ownership, validation, typed API, error mapping, callback safety |
| [`rustduck`](rustduck/README.md) | Facade | Re-exports `rustduck-core`; optional `ext` features |

The binding implementation flows `rustduck` → `rustduck-core` → `rustduck-sys`. `rustduck-core` and `rustduck-sys` remain independent from `ext/`; the `rustduck` facade uses optional feature dependencies to re-export extension namespaces.

AI development starts at [`AGENTS.md`](../AGENTS.md), which routes changes to the applicable documents under [`docs/ai/`](../docs/ai/).

User-facing usage and quick start: [root README](../README.md) · [简体中文](../README_CN.md).
