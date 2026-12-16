---
date: 2026-12-16
---

# Self-portal measurement reuse

The [first CI trial](https://github.com/seikika/seikika/actions/runs/49885540581/job/153732362180)
at `24392bed` recorded six Rust executions and one capture for each of five sources.
Staging, federation and the gate each reused 237 records. The plain assessment check
needed just 48 shell records. Three independent full reports would start 18
instrumented Rust suites. These counts exclude unrelated checks and workflows.

## Narrowed pilot

The earlier trial exposed a public import option and SDK. We removed those surfaces
before release. The [current example](../../examples/evidence-replay/README.md)
uses the internal self-portal job. Run these checks from the repository root on Linux
with the debug binaries and [self-portal prerequisites](../../.seikika/README.md).

- `cargo test --locked -p seikika-cli --test evidence` passed. A symlink to the pinned
  manifest from another portal initially mixed their inputs. The reader now checks
  the directory and filename too. Both report and assessment tests reject the mix.
- `mise run test:coverage-records` exercises the independently selected inventory,
  fresh attempts, timeout, cancellation and missing line data. The publisher retains
  native row times and records the tool versions separately from scoring inputs.
- A failed Ruff command with valid clean SARIF produced no pilot receipt. The original
  live reader and package scaffold retained their previous behavior.
- `cargo test --locked -p seikika-connector-runner` exercises both paths.

The experiment covers a single trusted job. It gives no assurance about provider
authorization, data retention or completeness in an unrelated system.
