# Measure once within the self-portal CI job

*Status: internal experiment in the debug CLI. [Decision D01M9ZWZK2XX72EYER1X4DBZCXS](../decisions/D01M9ZWZK2XX72EYER1X4DBZCXS.md).*

This is about the box. Several evaluations of this repository need identical inputs.
Run the measurement once, keep its observation time and attempt, and apply the
current policy separately for each consumer. Reusing a result four times still
counts as one observation.

## Run the pilot locally

Follow the [worked example](../../examples/evidence-replay/README.md) in a clean checkout.
The Rust-only task `mise run evidence:rust` takes a new directory outside the checkout
and measures the six instrumented suites. The full task `mise run evidence:self` also
measures Python and JavaScript coverage, Ruff and shell lint. Choose one per attempt.
Both use PyYAML. The full task builds the debug binaries.

The pilot accepts only the repository's root self-portal and the expected in-image
runner instances. The caller pins the exact plan bytes through a separate step output.
Use inputs within the same job, checkout, run and attempt. An untrusted producer
can fabricate both bytes and hashes. Git status also excludes ignored files. These
checks assume the same trusted build environment throughout the job.

## What changes in CI

The publisher checks the roster independently of tool findings. It checks tool versions
before and after capture, records a fresh attempt, and writes the plan last. At most
three collectors run at once. The Ruff capture requires a successful command and
complete SARIF output. Live runner behavior remains unchanged. Each private directory
contains normalized results, diagnostic tool versions and platform information, and
raw LCOV traces that can include local paths. Delete it with the job.

Staging, federation parity, assessment and the baseline gate receive the same pin.
A consumer checks the checkout, job, filenames, hashes, scope, attempts, timestamps
and exact subject lists before live collection. Missing, corrupt or expired inputs
stop evaluation. The maximum age is two hours. Plain assessment listings can omit
irrelevant inputs. Child portals retain their own collectors.

Only an ephemeral in-memory evaluation receives the rows. The pilot cannot publish
to hosted storage, reconcile deletions, verify an action, update a baseline or write
a successful assessment run manifest. It adds no public CLI flag, SDK method,
connector mode, report field or supported interchange format. Keep its variables
out of fixtures, cache reads and revision comparisons. Evidence settings stop at
the subprocess boundary for live connectors.

## Rollback and future decisions

Remove the capture step and its two environment variables on all four consumers
together. Live collection then resumes. No data migration or rollback of a published
protocol is needed. A previous policy decision still needs a fresh evaluation if
its inputs prove invalid.

Before committing to external interchange, validate version negotiation, measurement
identity, independent attempts, completeness, authorization, revocation, retention
and recovery. A scheduler, transport and storage backend must remain replaceable.
Keep external writers and destructive reconciliation disabled until those decisions
have evidence from different deployments.

The [contract trial](./evidence-contract.md) exercises those decisions separately
in a disposable database. Its CI test reads the existing Rust capture. Remove
that test step too when rolling back the publisher.

## Sources

- [Publisher](../../scripts/self_evidence.py) and [CI workflow](../../.github/workflows/ci.yml)
- [Private reader](../../crates/seikika-cli/src/report/evidence.rs) and [isolation tests](../../crates/seikika-cli/tests/evidence.rs)
- [Local cache](../../crates/seikika-cli/src/report/cache.rs) and [component portals](./component-portals.md)
