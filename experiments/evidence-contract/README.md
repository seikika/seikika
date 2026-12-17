# Rehearse evidence delivery

Seikika 0.13.0 supports the [version 1 profile](compatibility/profile.md) and
[offline report reader](../../docs/design/evidence-admission.md#opt-in-report-observations).
Try the [LCOV and Ruff example](../../examples/portable-observations/README.md).
The signed delivery protocols, scalar and typed drafts, topology simulator and
admission ledger below remain isolated [experiments](../../docs/design/evidence-contract.md).
They create disposable keys, workers and stores.

## Exercise upgrades and rollback

The [portable profile](compatibility/profile.md) separates the source state
from the Git-specific early prototype. Use the pinned Go 1.27 toolchain,
Python and Node from the setup below.

```bash
node --test experiments/evidence-contract/compatibility.test.mjs
```

The test builds the hash-pinned [original reader](compatibility/frozen.go)
and runs the [prospective reader](compatibility/future.py) as separate
processes. Both must relay optional metadata byte for byte. A reader that
cannot handle a required extension must refuse it, then read the historical
fixture again. The new reader understands a stream offset and a measurement
precision extension. CI also runs this matrix in the full rehearsal.

## Run the complete trial

Start in the repository root on Linux with the [maintainer setup](../../.seikika/README.md).
Use Node 24.4 or later in the 24 series, Python 3.11 or newer, the pinned Rust and Go toolchains, Bash, Bats,
jq, coreutils and OpenSSL 3. Allow child processes and loopback connections.
The first build needs the locked Cargo dependencies. The tests use local exports
and open no provider connections.

```bash
work=$(mktemp -d)
mise run rehearse:evidence "$work/report"
```

Open `index.html` in that directory. Check **How often did Ruff run?**
Each batch evaluates ten reports over the same five files. Expect ten
Ruff starts live, one across concurrent captures and zero on replay.
The lab runs this workload once and records the numbers in `results.json`.
Use Ruff 0.14.0 and build the CLI and Runner before testing.

Select **Distributed CI** and step back
from the last event. The retry adds a delivery while the sample count stays at
four. Move back one more step and the missing shard has prevented publication.
Select **Enterprise lifecycle** to follow a team moving divisions. The event
counts distinguish original executions from copies accepted by each destination.

The offline run leaves the pilot criterion open. To include real measurements,
use the [self-portal example](../../examples/evidence-replay/README.md). Its
publisher requires a clean checkout. In CI download the **evidence-lab**
artifact from the self-portal job. It contains the interactive report, per-run
`results.json` and a standalone portal with scoring inputs. To check the score
again, point the CLI at its portal.

```bash
target/debug/seikika report "$work/report/portal" --fixtures
```

Select **Immutable observations** to inspect semantics, interoperability,
operations, evolution, security and adoption separately. Change the selection
to **Draft delivery**. The 20 reader and writer pairs apply only to that
signed scalar profile. The [scorecard](./portal/seikika.yaml) records 24
independent questions. Each result shows one exercised check or an open
question. This replaces the earlier overall medal. No score grants admission.

Compare **Attestation** with **Hybrid**. Both carry an incorrect claim in
one fault probe. Only one retains the original line counts. Follow the
[comparison guide](./alternatives/README.md) for the four restricted formats
and their [standards review](./alternatives/standards.md). Inspect the
[two sites](./sites/README.md) to see why 82% passes one evaluation and
fails the other. Both sites are local and share a controller.

A failed rehearsal exits nonzero. Treat a directory without a completed
report as incomplete.

The [typed observation trial](./candidate/README.md) adds two independent
implementations of one profile, a native retention drill and an opt-in
comparison across CI and Pages. Its typed interoperability result is
separate from the older scalar matrix and the four design alternatives.

## Isolate a failure

Run a smaller check from the repository root. The model prints the failing seed,
sequence and actions on disagreement. Substitute the seed in the last command
to reproduce a different trial in a new directory.

```bash
mise run test:evidence-contract
node experiments/evidence-contract/topologies.mjs 708
node experiments/evidence-contract/model.mjs
node experiments/evidence-contract/conformance.mjs
node experiments/evidence-contract/deployment.mjs
node experiments/evidence-contract/alternatives/compare.mjs
node --test experiments/evidence-contract/sites/index.test.mjs
node experiments/evidence-contract/readiness.mjs "$work/second" 37
```

| Check | What it exercises |
| --- | --- |
| [Topology simulator](./topologies.mjs) | Local, offline, CI, matrix, distributed, remote, artifact, polling, webhook, federation, tenant, history, air gap and hybrid cases |
| [Provider simulation](./provider.mjs) | Loopback HTTP, interrupted pagination, quotas, mutable tickets, expiring artifacts, late metrics, partial uploads and asynchronous analysis |
| [Enterprise trial](./enterprise.mjs) | One parent, three divisions and twelve teams with distinct keys and stores, upgrades, transfer, revocation and restore |
| [State model](./model.mjs) | Bounded reachability and 100,000 seeded traces against the reducer, with a signed subset through SQLite |
| [Operational drill](./deployment.mjs) | Concurrent process writers, lost acknowledgements, restart, tenant isolation and a reader restricted to an older draft |
| [Native exports](./native.test.mjs) | JUnit, SARIF, npm lockfiles and GitHub Actions attempts |
| [Shadow comparison](./shadow.mjs) | Reuses existing coverage and lint data, retaining a digest of native material and comparing selected values, times and failing IDs |

## Try an independent implementation of the signed scalar draft

Give an implementer the [NDJSON profile](./profile.md) and [inputs](./vectors.json)
without the reference source. Build their candidate locally. Run the harness as
shown with an absolute executable path replacing the example. Each example here
uses an existing client as an additional participant to check the handoff.

```bash
node experiments/evidence-contract/conformance.mjs reader python3 -B implementations/python.py
node experiments/evidence-contract/conformance.mjs writer bash implementations/produce.sh
```

The command runs under this directory, with the caller's permissions. Use only
trusted programs in an isolated environment without credentials. Writers receive
a disposable test key. Readers receive public grants. Each writer must match the
signed bytes and pass every reader. Each reader must reject the negative cases,
preserve exact bytes and recover on the next valid request. Capture the exact
revision, toolchain, reproduction command, disagreements and any clarifications.
The [original results](../../docs/research-log/2026-12-16-evidence-topology-and-conformance.md)
record what failed before the fixes.

## Independent deployment review

An operator can run the same trial locally and shadow an existing read-only
source. Separately record the administrator, backend, transport, trust policy,
coverage window, source cursor and inventory authority. Compare the original
and replayed rows and decisions under the same policy. Measure executions,
elapsed time and bytes. Withhold promotion on any unexplained difference.
Revoke a test key, recover a backup and replay an interrupted delivery. Record
whether consumers can identify every affected decision and resume live collection.
Review only sanitized summaries with the operator's consent. Do not upload keys,
native reports or tenant records. The proposal requires two independent reviews and a new release
decision before changing the adoption result.

## Limits

The [ledger](./admission.mjs) trusts the controller, clock and database.
It caps each publication at 32 packets of 1 MiB and 1,000 IDs each. A checkpoint
is required after 32 state changes. The signed profile carries scalar projections.
Repartitioning one measurement preserves its identity. Observations from the same
source at different destinations count separately at each destination.

Logical pruning retains deduplication metadata. The trial cannot establish
physical erasure, detect a wholesale storage rewind, or establish transitive
revocation. The three draft minors share a test payload. They do not establish
compatibility across independently released products.

## Check a deployment across a database restore

Use the built CLI from a Linux checkout. Python 3.11 or newer includes the
SQLite driver. For PostgreSQL, use a non-root account with PostgreSQL 16
binaries under `/usr/lib/postgresql/16/bin` or set `PGBIN` to their directory.
The [trial](operation.py) creates its own disposable databases. PostgreSQL
uses a private Unix socket without a TCP listener. It never needs an existing
database URL. Do not run it with Python assertions disabled.

```bash
python3 -B experiments/evidence-contract/operation.py
mise run acceptance:observations
```

Both commands must print a three-level publication check and a successful
recovery. Set `SEIKIKA_PREVIOUS_BIN` to the absolute path of a trusted older
CLI to use it for the middle portal. Without it, all three run the current
binary. The rehearsal passed locally with the checksum-verified 0.12.1
release between two new builds, for both database engines. The older portal
receives the existing public report format. It never interprets a new
observation or launches a child measurement.

The producer reads an epoch and two services in one statement. Two readers
use separate directories, plans, grants and policy thresholds. One service
fails under only the stricter policy. After the failed transaction, restore,
issuer rotation and changed plan controls, the stricter reader must reject
a restored epoch while the other can still replay its authorized history.
Each parent receives only the publication of its immediate child.

One administrator runs these processes. Operator trust is simulated through
separately supplied plan digests. Removing access to a plan controls future
admission at that reader. A copied plan, its digest or an exported report
cannot be recalled this way. Keep the current authorization and monotonic
revision outside the database being restored. Review affected decisions if
either can be rolled back. Never execute SQL delivered inside a packet.

The trusted controller also checks that each subject ID agrees with the
portal's mapping from the record name. The generic reader cannot infer that
relationship. After restore the controller denies an attempt to reuse the
old revision for new bytes and accepts a higher revision. The real SQL
source in a deployment must enforce revision allocation across writers.
The test models a one-minute export delay and checks the original row
time in the child publication after both hops.
