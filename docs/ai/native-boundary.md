# Native, FFI, and Lifecycle Boundaries

Read this document for `rustduck-sys`, C ABI, CXX, unsafe Rust, raw pointers,
callbacks, native adapters, worker shutdown, or cross-thread control.

## Boundary ownership

`rustduck-sys` alone declares raw `tspy*` functions and CXX signatures.
`rustduck-core` is the safety membrane that validates input, owns native
handles, defines lifetimes, maps errors, and exposes typed results. The facade
calls the safe core API exclusively.

Native adapters compile against TSDuck 3.44.x headers. Internal C++ classes and
fields are version-specific implementation details. Isolate
their use in the matching native adapter and re-review layout, ownership,
exception, and thread assumptions whenever the supported header line changes.
Treat build-selection variables and paths as untrusted input. Validate them and
fail clearly for incomplete or mismatched installations. Reject control
characters before paths or `tsconfig` values reach line-based Cargo directives;
preserve valid spaces in installation paths. Exercise corrected callbacks
against the installed TSDuck library during release checks.

## Pointer and unsafe rules

Use the pointer type that states the pointee:

- byte pointers only for buffers with an explicit length and lifetime;
- character pointers only with an explicit encoding contract;
- `c_void` only for genuinely opaque C ABI objects;
- typed CXX opaque pointers for C++ objects known to the bridge.

Preserve typed object pointers across the bridge. Use `u8*` exclusively for
byte buffers with an explicit length. For every pointer, establish nullability,
ownership, alignment, initialized length, mutability, lifetime, allocator, and
thread affinity.

Keep unsafe blocks narrow. Put a local `SAFETY:` comment beside each one that
proves the actual pointer, lifetime, aliasing, bounds, and callback conditions.
Manual `from_raw`, destruction, or `Send`/`Sync` implementations also require
proof of matching allocation, exactly-once release, and synchronization.

## Calls, exceptions, and results

Every native operation that can throw or fail returns an explicit status,
error, or result object. Catch C++ exceptions in the adapter and map them to a
Rust `Result`. Each failure produces an explicit error, and each success
produces a complete valid value.

A CXX declaration that generates a safe Rust function validates caller input in
its native adapter and maps violations to its result. Declare `unsafe fn` when
the caller must uphold a precondition that the adapter cannot establish.

Contain Rust panics before control returns to C or CXX. Public error messages
identify the safe operation and use safe identifiers while omitting native
pointers and sensitive buffers.

Analyzer adapters build owned bridge snapshots before core conversion. Native
field reads remain in the version-matched builder, and PMT CA information is
collected through supported TSDuck mechanisms rather than exposed collector
internals.

## Callbacks

A callback must validate all native data before dereference, recover typed state
only from a live synchronized owner or registry, avoid locks around user or
reentrant native code, contain panics, perform bounded work, and return the
documented native failure value when routing fails. Borrowed native buffers are
decoded or copied before return, so their boundary lifetime ends with the call.

Memory event codes and routing keys stay private to the registry/callback layer;
safe callers use typed endpoint configuration.

TSDuck asynchronous reports lack per-report userdata. Their wrapper uses a
synchronized process-wide destination: reports may clone the same forwarder,
while construction with a different destination returns an error until the
first is fully released. Keep the destination alive through native termination,
when callbacks have quiesced. The C++ trampoline is `noexcept`, and the Rust
boundary records owner-visible decode or panic failures.

## Workers, owners, and abort tokens

Release a native owner after dependent workers, callbacks, references, and
in-flight requests have stopped. Make shutdown order explicit in fields,
guards, `Drop`, or termination methods.

Processor, switcher, analyzer, and monitor owners are `!Send + !Sync`.
Because TSDuck 3.44 `ts::TSProcessor::isStarted()` remains true until
`waitForTermination()` completes, `RustDuckTSProcessor` runs
`tspyWaitTSProcessor` on an internal native waiter thread started after
`tspyStartTSProcessor` succeeds. `try_wait` probes that waiter's completion
state on the owner thread and joins the finished waiter immediately when
processing has stopped; `wait_for_termination` and `Drop` join the waiter
before releasing the native processor.

`AbortToken` is the narrow exception: it is a cloneable, request-only shared
native token. It may request abort across threads before start, during start,
or while running; early requests stay sticky through startup, startup-phase
requests defer native abort until `tspyStartTSProcessor` finishes, running
requests dispatch `tspyAbortTSProcessor` at most once, and post-finish or
post-close requests are ignored. Owner teardown closes the token and drains
in-flight requests before joining the waiter and freeing the processor. Its
public surface contains only the infallible, best-effort `request`. Wait,
start, and deletion remain processor-owner operations, and the processor
remains `!Send`.

Memory endpoints execute through private C++ `ts::InputPlugin` and
`ts::OutputPlugin` adapters registered in `ts::PluginRepository` instead of
TSDuck's event-handler registry, avoiding the host-wide
`PluginEventHandlerRegistry` mutex across blocking queue operations.

## Review evidence

For each boundary change, record:

1. the exact ABI and owner of every allocation;
2. pointer categories and proofs for nullability, bounds, alignment, lifetime,
   allocator, and thread access;
3. panic and exception containment;
4. failure and callback-error representation;
5. changed TSDuck-version assumptions;
6. integration, lifecycle, and failure tests covering the contract.
