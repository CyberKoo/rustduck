# Change Workflow

Read this document before every repository change. It carries the process that
applies to every change; task-specific rules are routed by `AGENTS.md`, and test
expectations live in [`testing.md`](testing.md).

## Hard constraints

- Define the intended contract and its acceptance evidence for every change.
- For a defect fix, reproduce the failure, identify its root cause across the
  complete ownership boundary, and prove the correction with a regression test
  that fails before the fix and passes after it.
- State only what you observed: report a check as passed only after running it,
  and report every unrun validation as pending.
- Stop and ask before proceeding when evidence is insufficient, the owner is
  unclear, or you would need to deviate from a rule.
- Run the applicable gates in "Validation" and record the exact commands and
  results.

## Before editing

1. Inspect `git status --short` and keep unrelated user work intact.
2. Load the task-specific rules routed by `AGENTS.md`.
3. Locate the owning module, callers, tests, build inputs, and public exports.
4. State the behavior or invariant to preserve and identify every crossed crate,
   native, lifecycle, or public boundary.

Identify the complete ownership boundary that contains the requested change.
Trace similarly named components to their actual contracts before selecting an
owner.

## Stop and ask

Pause and ask the user before proceeding when:

- a reported defect cannot be reproduced, or the evidence does not establish
  its root cause;
- the owning boundary or the correct contract is ambiguous;
- a requirement is unclear, or two rules or the task conflict;
- satisfying a rule would require deviating from it or from the current API.

Report the specific blocker, the evidence gathered, and the options you see,
then continue after the user confirms the direction.

## Defect fixes

Reproduce the failure, identify its root cause, and replace the faulty state,
ownership, or data flow with the correct complete logic. Cover every reachable
path governed by that contract, including adjacent failure and lifecycle paths.

Regression tests must fail for the original cause and prove the corrected
contract. Review the surrounding call chain for the same faulty assumption.
Reject minimum-diff patching, symptom masking, hard-coded case handling, and
fallbacks that conceal an unresolved failure.

## While editing

- Change the existing owner and update all consumers of a changed contract.
- Add or update behavior tests with the implementation.
- Keep sources, public exports, tests, documentation, and manifests in sync as
  their contract changes.
- Avoid speculative abstractions and new dependencies; prefer the standard
  library and dependencies already in the workspace.
- Preserve compiler and Clippy lint strength. Build scripts use local,
  explicitly declared inputs. Logs and fixtures use distributable data and
  safe identifiers.
- Scope rewriting tools to files owned by the current change.

## Validation

Run the narrowest applicable commands first:

```sh
cargo test -p rustduck-core <test-name>
cargo test -p rustduck-core --test binding
cargo test -p rustduck-core --test native_failures
cargo test -p rustduck --all-features
```

Report-forwarding tests serialize access to their process-wide callback
destination. Continue with the applicable repository gates:

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets
cargo test --workspace --doc
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo +1.85.0 check --workspace --all-targets --locked
git diff --check
```

Documentation-only changes require at least relative-link validation and
`git diff --check`; run formatting when source files are already part of the
working diff. Native changes also require the TSDuck-dependent integration
tests and inspection of compiler diagnostics. If the local TSDuck environment
blocks a command, run independent checks and report the exact failure. See
[`testing.md`](testing.md) for the evidence each area requires.

## Handoff and definition of done

Confirm every item before yielding:

- [ ] the intended contract and acceptance evidence are identified;
- [ ] each defect fix has a reproduced failing path, an identified root cause,
      and a regression test that fails before the fix and passes after it;
- [ ] every consumer of a changed contract is updated;
- [ ] Rustdoc, READMEs, manifests, and changelogs match the change;
- [ ] the applicable gates are run, with exact commands and results recorded;
- [ ] any unrun validation, environment blocker, or pre-existing failure is
      reported as such.

At handoff, summarize behavior and compatibility impact, list the exact checks
actually run, and distinguish pre-existing or environment-blocked failures from
new ones.
