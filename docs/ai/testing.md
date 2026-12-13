# Testing and Behavior Evidence

Read this document when adding or changing tests or user-observable behavior.

## Layers

Use the narrowest deterministic test that proves the change, followed by the relevant integration layer. Unit tests cover pure conversion, validation, queue state, plugin serialization, and extension layout behavior; module and integration tests cover lifecycle, queue, endpoint, callback, and public binding behavior.

## Required behavior evidence

| Area | Required behavior evidence |
| --- | --- |
| Pure conversion/configuration | valid, invalid, boundary, and serialization cases |
| Queue or endpoint | full/drop/backpressure, close/abort/EOF, waiter wakeup, routing cleanup |
| Processor/switcher/monitor | start failure, repeated lifecycle calls, abort, termination, retained dependencies |
| Abort token | cross-thread request, request during start, closed no-op, owner-thread `try_wait` |
| Analyzer | packet alignment, feed/reset, owned snapshot, atomic failure state |
| Report callback | decode failure, panic containment, destination sharing/rejection, asynchronous cleanup |
| Native/FFI | null or invalid results, exception mapping, callback re-entry, allocation cleanup |
| Resync/packet extensions | supported layouts, fragmented input, bounded stall/EOF/recovery, continuity errors |
| Public API | facade exports, Rustdoc example, compatibility and migration behavior |

Tests assert observable errors, state transitions, packet counts, and cleanup. Native-dependent tests fail with actionable setup information when prerequisites are missing.

## Determinism

Tests use synchronization and explicit timeouts rather than arbitrary sleeps, wall-clock assumptions, or external networks. A test that needs TSDuck states the required installation and fails with an actionable message when it is absent.

Keep production safety intact when writing tests; use a test seam or a small pure helper when the native dependency is unnecessary.

## Quality

Test names describe behavior and failure mode. Assert observable contracts rather than private implementation details, including error variants, state transitions, packet counts, and ownership cleanup where relevant.
