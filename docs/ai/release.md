# Public API, Releases, and Supply Chain

Read this document for public API changes, SemVer decisions, dependencies,
release preparation, changelogs, or commit text.

## Compatibility commitments

Treat the facade API, public `rustduck-core` symbols, exposed sys/CXX types,
features, documented lifecycle, blocking/error behavior, MSRV, and supported
TSDuck line as compatibility commitments. Apply SemVer deliberately.

For a user-visible or breaking change, update Rustdoc and both `README.md` and
`README_CN.md` as applicable. Release changes also synchronize every published
package version, exact internal dependency, `Cargo.lock`, `CHANGELOG.md`, and
`CHANGELOG_CN.md`, with migration notes for breaking behavior.

Compatibility aliases must preserve the complete safe contract. Deprecations
provide a replacement and migration timeline; unsafe or misleading contracts
receive an explicit breaking migration.

## Dependencies

- Prefer the standard library and dependencies already in the workspace; add a
  dependency only for a concrete capability the workspace cannot already cover.
- Before adding a dependency, review its license, maintenance, Rust-version
  support, security history, transitive footprint, and native code.
- Update `Cargo.lock` only when package or dependency resolution changes and
  review that diff explicitly.

## Build, secrets, and data

- Build scripts operate offline from explicit repository, toolchain, and native
  prerequisite inputs. Package managers own dependency acquisition and
  vendoring outside build-script execution.
- Place compile-time tooling under build dependencies and runtime libraries
  under normal dependencies.
- Treat `TSDUCK_PREFIX`, `TSDUCK_INCLUDE_DIR`, and `TSDUCK_LIBRARY_DIR` as
  untrusted installation selectors. Validate their paths and the selected
  TSDuck version before native compilation or linking. Verify callbacks through
  integration tests against the installed TSDuck library.
- Supply credentials, private keys, and production endpoints through approved
  runtime configuration. Source, fixtures, logs, and errors contain
  distributable data and safe identifiers.
- Validate caller-controlled sizes before allocation. Bound buffers, queues,
  retries, and waits so malformed input produces an error with predictable
  resource use.

## Commits

On an explicit user request to commit, review staged files for generated output,
unrelated changes, safety reasoning, manifest alignment, version alignment, and
explained lock-file changes.

Commit messages use Conventional Commits:

```text
<type>(<scope>): <imperative summary>
```

Use `feat`, `fix`, `refactor`, `docs`, `test`, `build`, `perf`, or `chore` as
the type and a crate or subsystem as the scope. Keep the subject concise,
imperative, and focused on one behavior or boundary. Examples:

```text
fix(analyzer): preserve native reset errors
refactor(memory): separate callback registry from queue state
docs(ai): consolidate task-specific development rules
```

For a root-cause fix, the body explains the cause, the corrected invariant, and
the regression evidence. Breaking changes use `!` in the header and a
`BREAKING CHANGE:` footer with migration instructions.
