# Architecture and Ownership

Read this document for changes to crate boundaries, module ownership, source
layout, or dependencies between subsystems.

## System boundary

`rustduck` exposes selected TSDuck 3.44.x application functionality. TSDuck is
an external build and runtime prerequisite and remains responsible for transport
processing, plugins, and protocol behavior.

```text
rustduck -> rustduck-core -> rustduck-sys
    |
    +-- optional feature dependencies --> ext/resync -> ext/transport-stream
    +-- optional feature dependency  ---> ext/transport-stream

rustduck                 thin public facade and feature-gated ext namespaces
rustduck-core            safe API, ownership, validation, lifecycle policy
rustduck-sys             raw ABI, sole CXX bridge, native adapters
```

`rustduck-core` depends on `rustduck-sys`; both binding implementation layers
remain independent from `ext/`. The `rustduck` facade may depend on extension
crates through explicit optional features solely to re-export their namespaces.
Extension crates depend only on lower extension layers. Optional capabilities
stay outside workspace `default-members`.

## Layer responsibilities

### `rustduck-sys`

Owns official `tspy*` declarations, the single CXX bridge, generated
bridge-facing types, version-matched native adapters, native allocation and
destruction, and native build/link integration. The safe implementation layer
owns Rust queue semantics, ergonomic configuration, and public lifecycle policy.

### `rustduck-core`

Owns the safe public implementation: native-handle ownership, Rust lifetimes,
validation, typed configuration, error mapping, callback safety membranes, and
conversion of owned bridge results into public models. Raw pointer work stays
in narrow boundary functions rather than ordinary queue or business code.

### `rustduck`

Its complete responsibility is re-exporting the stable core API and
feature-gated extension namespaces. Native state, validation policy, callback
routing, and implementation behavior stay with their lower-layer owners.

### `ext/`

Contains optional, independently usable utilities. New extensions must have a
clear owner and remain usable outside the facade. Extension dependencies flow
toward lower extension layers, while the facade provides feature-gated public
access.

## Ownership decisions

Organize code by reason for change. File size serves only as a navigation
signal. Keep these boundaries:

- analyzer native field access and snapshot construction in the sys adapter;
  owned public-model conversion in core;
- processor abort tokens request-only; owner wait and deletion remain with the
  processor;
- shared plugin values and serialization separate from processor/switcher host
  implementations;
- memory queue state, endpoint lifecycle, registry, and callback routing in
  separate owners;
- transport-stream constants outside the memory implementation;
- common host state limited to shared lifecycle behavior; each host-specific
  behavior remains in its owning module.

Extract a shared contract only when multiple components genuinely own it. Each
new module must retire a proven duplication or dependency problem while
preserving the dependency direction and single-bridge design.

## Native build inventory

`crates/rustduck-sys/build.rs` contains the only `NATIVE_SOURCES` and
`NATIVE_HEADERS` manifests. Compilation, change tracking, compile-command
generation, and native file completeness derive from them. Add new native files
to the appropriate manifest. Keep build, analysis, profiler, and tool-generated
output untracked through repository ignore rules.

The change workflow owns documentation structure and link validation. The build
script owns native source and header validation. `build_support.rs` keeps pure
path and directive validation available to ordinary Rust tests.
