# Measure once within the self-portal CI job

**Status — Internal CI optimization in the debug CLI.** The [pilot decision](../decisions/D01M9ZWZK2XX72EYER1X4DBZCXS.md)
applies only to the self-portal job. For external producers see the
[supported formats](data-maintenance.md).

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
stop evaluation. The maximum age is two hours. Assessment listings, and queues without briefs or a campaign, can omit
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

The [public file readers](data-maintenance.md) and this pilot have separate
lifetimes. Replacing the pilot requires matching source rosters, original times,
attempts and all four consumers' decisions under the same job isolation.
Keep external writers and destructive reconciliation disabled until
[independent deployments](evidence-contract.md#before-opening-hosted-admission)
demonstrate authorization, revocation, retention and recovery.

The [contract trial](./evidence-contract.md) exercises those decisions separately
in a disposable database. Its CI test reads the existing Rust capture. Remove
that test step too when rolling back the publisher.

## Opt-in report observations

Starting in 0.13.0, `seikika report`
accepts an explicit operator plan. The [portable reader](../../crates/seikika-cli/src/report/portable.rs)
is separate from the debug pilot above. It consumes the
[versioned envelope](../../experiments/evidence-contract/compatibility/profile.md).
All rows enter a fresh in-memory store. Policy changes are evaluated on
every call. Skipping a connector still removes its contributions from the
evaluation, so compare like selections and check for unknowns.

| Selection | Work permitted |
| --- | --- |
| No plan | Ordinary report behavior |
| Plan only or require-existing | Verify every pin. No measurement connectors run. |
| prefer-existing | Measure only explicitly unpinned sources. A damaged or absent pinned file fails. |
| observe-only | Compare every pinned set of facts with a live run, fail on drift and score live observations. |
| live | Run the unpinned request. With a private capture destination, share that one attempt across cooperating processes. |

Operators select the portal, scope, state, expected subjects, task identity,
issuer, interpretation procedure, required fields and age limit. A transferred
plan needs an independent digest from the trusted controller. The destination
directory and all its parents must be controlled by the operator. The caller
must identify changes to external tools, ignored files and the environment.
A label or digest from a producer cannot establish the truth of a measurement.

The plan defaults to `timestamped: false`. Set it to true only for a source
that stamps every record. A missing timestamp stays missing in policy even
though the packet has a capture clock. Mixed sources are refused. Shadow
checks include any policy-visible timestamps. A changed time can cause
drift even when all other inputs agree. JSON output leaves sourceRevision
null and HTML cannot run identity or publication hooks.

Runner SARIF capture requires an isolated Ruff run over an explicit list
of Python files. Use the [exact arguments](../../npm/site/src/content/docs/operators/observations.md)
and independently verify the inventory and a known failing file. A directory
scan can silently skip an excluded file. A failed invocation or warning stops
capture. Other configurations and formats need a checked NDJSON adapter. See the
[workload](../../experiments/evidence-contract/economics.mjs) for a
nonzero exit control. Capture directories are single-attempt resources.
Count executed events separately from the reads of a completed capture.

The [CLI tests](../../crates/seikika-cli/tests/observations.rs) cover the
failure modes. To inspect real process counts on Linux with the pinned
maintainer tools, build the CLI and runner, then run the workload.

```bash
cargo build --locked -p seikika-cli -p seikika-connector-runner
node experiments/evidence-contract/economics.mjs
```

The workload checks the same five files through Ruff ten times per mode.
The independent process counter must report ten live launches, one for a
shared capture, and zero for replay. Every report must preserve the clean
and failing controls. The diagnostic times and memory totals describe
different execution schedules. They cannot predict savings on a production
repository. The packet size excludes native artifacts, which stay local.

## Sources

- [Publisher](../../scripts/self_evidence.py) and [CI workflow](../../.github/workflows/ci.yml)
- [Private reader](../../crates/seikika-cli/src/report/evidence.rs) and [isolation tests](../../crates/seikika-cli/tests/evidence.rs)
- [Local cache](../../crates/seikika-cli/src/report/cache.rs) and [component portals](./component-portals.md)
