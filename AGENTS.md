# Agent Instructions — rustduck

This is the authoritative entry point for AI-assisted development in this
repository. Detailed rules are routed by task under [`docs/ai/`](docs/ai/).
`.rules` provides compatibility routing, and package READMEs describe current
component context.

## Project guardrails

- `rustduck` provides a Rust binding and safe facade for TSDuck 3.44.x. TSDuck
  supplies transport processing, plugins, and protocol behavior.
- Preserve the dependency direction `rustduck -> rustduck-core -> rustduck-sys`.
  Optional crates under `ext/` remain independently usable; the binding core
  depends exclusively on crates within its three-layer boundary.
- Keep raw declarations, the sole CXX bridge, and version-specific C++ adapters
  in `rustduck-sys`; keep ownership, validation, and typed safe behavior in
  `rustduck-core`; keep `rustduck` a thin re-export facade.
- Treat unsafe operations, raw pointers, callbacks, native exceptions, worker
  shutdown, and abort tokens as boundary code requiring local safety evidence.
- Fix root causes across their complete ownership boundary and prove the
  corrected contract with regression evidence. Symptom patches and
  minimum-diff fixes are incomplete work.
- Write rules, comments, documentation, and handoff text in affirmative
  language. Replace every double-negative construction with a direct statement
  of the required action, owner, state, or result.
- Preserve unrelated working-tree changes. Create a branch or commit only after
  an explicit user request.

## Required reading

Read [`docs/ai/workflow.md`](docs/ai/workflow.md) before every repository
change, then load only the rules matching the task:

| Task involves                                                                                     | Read                                               |
| ------------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| Crate boundaries, module ownership, moving code, or adding a crate/module                         | [`architecture.md`](docs/ai/architecture.md)       |
| Safe Rust APIs, types, errors, validation, Rustdoc, queues, or performance                        | [`rust.md`](docs/ai/rust.md)                       |
| `rustduck-sys`, C/CXX, unsafe, raw pointers, callbacks, native workers, or cross-thread lifecycle | [`native-boundary.md`](docs/ai/native-boundary.md) |
| Adding or changing tests or user-observable behavior                                              | [`testing.md`](docs/ai/testing.md)                 |
| Public API, SemVer, dependencies, releases, changelogs, or commit text                            | [`release.md`](docs/ai/release.md)                 |

Read every matching document when a task crosses boundaries. Package READMEs
describe the current component inventory; source, tests, and generated bridge
signatures are the evidence for implementation details.

## Rule precedence

User instructions take precedence. Otherwise, the most task-specific rule wins.
When a rule conflicts with the current API, toolchain, or compiler evidence,
preserve safety, stop, and report the conflict for the user's resolution before
proceeding.
