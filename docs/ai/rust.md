# Safe Rust, APIs, and Performance

Read this document for changes to safe Rust types, validation, errors, public
APIs, documentation, queues, allocation, or performance-sensitive code.

## Rust baseline

- Use edition 2024 and the workspace `rust-version`.
- Follow Rust naming conventions and let rustfmt order module-scope imports.
- Keep visibility minimal and import from the narrowest useful module.
- Prefer small functions that name an operation or invariant; avoid abstractions
  that only hide a simple expression.
- Library code uses explicit imports, and raw FFI names stay inside their
  boundary modules.

## Types and validation

Use enums, newtypes, and dedicated configuration structs when they encode real
units, ranges, ownership, lifecycle, or mutually exclusive choices. Avoid
ambiguous boolean pairs and sentinel values. Use `Option` for absence and
`Result` for failure.

Validate packet layout, sizes, option combinations, and integer conversions at
the outermost safe boundary. Convert native results once into complete owned
Rust values. Public models contain complete safe values; bridge structs and
opaque native handles remain boundary types.

Borrow for call-scoped access. Clone `Rc` or `Arc` to extend a proven lifetime.
Use `Rc` for deliberately single-threaded ownership and `Arc` for required
cross-thread sharing. Shared ownership represents one proven shared lifecycle.
Use atomics for independent state with a stated ordering; use a lock for a
multi-field invariant.

## Errors and panics

Use the crate's existing `Result` and error type for recoverable configuration,
allocation, queue, callback, and native-operation failures. Add an error variant
only when it improves caller action or observability. Include safe operation
context using safe identifiers. Error context omits raw addresses, secrets, and
packet contents.

Input-dependent and native-dependent paths return observable errors. Reserve
`unwrap`, `expect`, `unreachable!`, and `panic!` for invariants proven by
construction, with a short justification and supporting evidence. Use
`let _ = ...` only for an explicitly best-effort operation whose contract
defines the discarded failure.

Represent lifecycle states explicitly when they change which calls are legal.
Repeated shutdown, failed start, EOF, abort, and non-blocking probes must have
deterministic documented results rather than silently consuming an `Option`.

## Queues, blocking, and allocation

- Keep memory queues bounded with explicit validated capacity and named drop or
  backpressure behavior.
- Closing or aborting must wake relevant waiters; a closed queue rejects new
  packets, while EOF, abort, and failure remain distinguishable.
- Release mutex guards before calling TSDuck, invoking user code, waiting on
  another blocking operation, or performing potentially blocking I/O.
- Protect a condition predicate and its transitions under the same mutex, wait
  in a rechecking loop, and define lock ordering when multiple locks exist.
- Measure allocations, copies, contention, and callback latency before adding
  buffering, atomics, unsafe casts, or zero-copy claims.
- Keep packet copies at the documented ownership boundary. A caller's borrowed
  buffer remains call-scoped.

Native owners use `!Send + !Sync`. A boundary-specific proof may define a
narrow cross-thread control type. Read `native-boundary.md` for workers,
callbacks, and abort tokens.

## Public documentation

Public items require Rustdoc covering purpose, ownership, lifecycle, failure,
blocking, and thread-safety where relevant. Document units and packet formats.
Examples compile by default; use `no_run` only for an external native runtime or
an intentionally blocking operation.

Unsafe public functions require a `# Safety` section. Comments explain external
constraints or non-obvious invariants rather than restating code. Keep Rustdoc
aligned with the public behavior it documents; public README and changelog
synchronization is owned by `release.md`.
