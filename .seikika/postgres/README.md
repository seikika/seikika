# PostgreSQL release review

**Local maintainer standard.** A routine upgrade should need only an
image change. Keep the previous supported image able to read and write the
advanced database safely throughout the rollback window. Preserve the existing
[store and DX migration paths](../../docs/design/schema-contracts.md). This
advisory portal uses the existing verifier and adds no runtime service or CI gate.

## Decide what the release can claim

| Scorecard | Level and handbook decision | Evidence to inspect |
| --- | --- | --- |
| postgres-change | [Bronze · consistent](../../standards/postgres-history.guide.yaml) | Released SQL, actual catalogs, rejected invalid writes |
| | [Silver · compatible](../../standards/postgres-upgrade.guide.yaml) | Old → mixed → old → new transcript, including denials and operator actions |
| | [Gold · available](../../standards/postgres-availability.guide.yaml) | Blocked sessions, concurrent traffic, interruption and retry |
| postgres-operations | [Silver · within-budget](../../standards/postgres-workload.guide.yaml) | Correct results, paired plans and client measurements by workload |
| | [Gold · recoverable](../../standards/postgres-recovery.guide.yaml) | Isolated restore, independent checkpoints, recovery and data loss intervals |

Each level requires every preceding level on its card. Inspect individual
rules even at level `none`. An omitted observation earns no credit. A known
violation fails even alongside a gap. A green card covers only its declared
matrix. No universal latency target or indefinite version support is implied.

Before a run the release owner records the candidate commit, immutable image IDs,
supported upgrade sources and rollback targets, affected schemas, client roles,
PostgreSQL versions, fixture digests and limits. Start with PostgreSQL 16 and
the previous supported image. Include all advertised direct upgrades and SQL
consumers, including readers outside the ledger. Ask the operator to confirm
traffic, available storage and downtime constraints. An untested supported pair
stays in scope. Track database major upgrades separately.

## Review the change as a DBA

1. **Protect history.** Run the [existing CI comparison](../../mise.toml) against
   the merge base and repeat against released contracts. Review the inventory in
   both revisions for removed contracts. Append SQL with explicit schema names.
   Keep migration order in sync with the startup list. Declare stable keys,
   nullability, uniqueness, checks, references and delete behavior in the
   database where enforceable. Document JSONB shape, defaults and older readers'
   treatment of missing and unknown fields. Compare actual definitions and
   invalid writes, including uniqueness races, on clean and upgraded databases.
2. **Expand first.** Add an optional representation or a versioned view.
   Keep old reads and writes working. Use explicit column lists. Define which
   representation wins when an old writer updates a backfilled row. Backfill
   in bounded, resumable key ranges outside long startup transactions. Commit
   progress with each batch and reconcile concurrent edits before switching
   reads. For CHECK and foreign key changes, consider adding NOT VALID and
   validating in a later transaction. New writes are checked immediately.
3. **Prove rollback.** Seed real old-format records. Exercise both clients'
   mutations, repeat delivery, a scoped token denial, native revision ordering,
   publication and tuple consistency, run recovery and DX view reads. Compare
   with a trusted transcript after each switch. Keep incompatible writes disabled
   until old readers are retired. Retire columns or views only in a later
   release with evidence no supported client depends on them, a tested recovery
   path and explicit notice. Raise minReader or minWriter as appropriate. An
   accurate refusal still breaks a promised upgrade path.
4. **Limit interference.** Record the strongest lock, lifetime through commit,
   rewrite or validation scan, peak disk, WAL and replica lag for each step.
   Bound lock waits below statement timeouts and bound the whole deploy including
   retries. Budget all replicas' pools, leases and migration sessions with
   administrative headroom. Test a long reader and concurrent startup. For a
   large live index, CREATE INDEX CONCURRENTLY cannot run inside either
   transactional path. Defer it or design a separately owned operation with
   progress, invalid-index detection, cleanup, retry and catalog reconciliation.
   Never bypass the contract with an undocumented manual step.
5. **Prove recovery.** Use least-privilege roles and test the real grants,
   schema ownership and search path. Restore a protected backup into a fenced
   target with external actions disabled. Include required roles, extensions,
   keys and WAL for the chosen restore method. Check epoch, current publication,
   token revocations, spent confirmations and new writes against an external
   checkpoint. Record recovery time and data loss separately. Restoring a
   backup during routine rollback would risk losing newer acknowledged writes.

## Review the plan as a query optimizer

Start from [PgStore](../../crates/seikika-store/src/pg.rs) and
[DX](../../crates/seikika-dx/src/db.rs). For each changed path capture the
parameter distribution, selectivity, projected bytes, sort order and calls per
request. Exercise hot and rare keys, skew, wide rows and realistic revision depth.
Include snapshot streaming, point reads, durable writes and affected background
jobs. Keep full-result reads deliberate. Bound interactive lists and use stable
ordering with a unique tie-breaker.

* Load representative synthetic data, run ANALYZE and compare the actual prepared
  query on the same PostgreSQL build and configuration. Inspect generic and
  custom plans when parameter skew matters. Collect EXPLAIN (ANALYZE, BUFFERS,
  WAL, TIMING OFF, FORMAT JSON) only in isolation. It executes the statement.
  Compare estimates with actual rows per loop, loop counts, filter losses,
  heap visits, reads, temporary spill and WAL. Check statistics and correlations
  before adding indexes. Preserve the results and time full delivery separately.
* Check existing key prefixes and sort direction. The raw-record key already
  serves exact lookups. For latest native values, compare mixed-direction order
  with the existing ascending key. For portal-filtered runs test an expression
  index against realistic selectivity. Check referencing foreign keys on parent
  updates and deletes. Prove any candidate also earns its write, storage and
  vacuum costs. A plan shape change alone never fails the workload clause.
* Use the [capacity harness](../../experiments/federation-load/POSTGRES.md)
  for a starting workload. Freeze warmup, repetitions, p95 calculation, minimum
  throughput, error and resource bounds before comparing interleaved base and
  candidate runs. Keep durability on. Include pool waits, dead tuples, long
  snapshots, autovacuum progress and checkpoint effects in the review. Repeat
  noisy cells. Recheck the served endpoint before attributing user latency to SQL.

The DBA and query reviewer each record a concrete adverse case, measurement
location, observed outcome, remaining uncertainty and proposed repair. Escalate
a scope dispute, incompatible client or unexplained regression to the release
owner. Preserve dissent. A manual exception should name the affected version,
owner, reason, mitigation and expiry and leave the measured result intact.

## Reproduce the scorecards

From the repository root with a current CLI, runner and assessments connectors,
Python 3.11+, PyYAML and the verification workspace prerequisites installed, run

```sh
export PATH="$PWD/target/debug:$PWD/target/verification/debug:$PATH"
export SEIKIKA_CONNECTORS_DIR="$PWD/target/debug"
mise -C verification run build
python3 -B verification/guide show postgres-upgrade
seikika validate .seikika/postgres
seikika test .seikika/postgres
python3 -B .seikika/postgres/test_collect.py
seikika report .seikika/postgres -o json
```

The last command scores the clean commit or a fully staged candidate. Unstaged
edits or untracked files leave all five outcomes unknown. With no
local history it shows five unknowns. Add `--fixtures` to the report for
examples. The [test](test_collect.py) demonstrates receipt creation and replay
using synthetic facts. It cannot certify a release.

## Measure a candidate

Run on Linux as a non-root user with PostgreSQL 16 server and client tools,
including pgbench, and Squawk 2.75.0 on PATH. Use a trusted checkout with
Cargo, the built UI and report assets and the tools above. The
[profile](profile.json) pins the previous source release and the local limits.
Prepare the old CLI and DX client from that exact revision in a separate
checkout. For an existing clean release build with its matching sources,
set RELEASE to the checkout and run this from the candidate root.

```sh
export BASELINE="$(mktemp -d)"
git -C "$RELEASE" rev-parse HEAD > "$BASELINE/revision"
cp "$RELEASE"/target/debug/{seikika,seikika-dx} "$BASELINE/"
python3 -B .seikika/postgres/check.py --baseline "$BASELINE"
```

The command rebuilds the candidate, checks both contract prefixes, reports
historical Squawk findings and stops on warnings in new migration files. It
runs real clients against a private socket-only cluster, starts loopback HTTP
servers and destroys the cluster after the test. No external database URL is
accepted. Run on a trusted isolated machine. It returns success only after
the non-fixture report shows every rule passing and both cards at Gold.

* [Schema and availability](database.py) compare the [reviewed release
  inventory](catalog.json) on fresh and upgraded databases after startup and
  two replays. Review intentional schema changes against the DDL before
  updating the inventory. The contention drill holds a long reader on 10,000
  tokens, interrupts DDL, observes the lock deadline and races two retries.
* [Client handoff and recovery](handoff.py) exercise scoped credentials,
  persisted writes, DX publication and a quiescent logical restore. The
  application role owns its test databases without superuser privilege.
  The no-loss objective assumes a write fence and an external checkpoint.
* [Workload measurement](workload.py) alternates release and candidate on
  16,384 synthetic rows, with an ordered full read, point reads and durable
  updates at one and four clients. Use the median of three windows per
  metric. Each p95 is nearest rank. Throughput includes client launch.
  WAL deltas cover the isolated cluster. A short snapshot window is a smoke
  check. These local limits do not establish production SLOs.

Keep the printed evidence directory private. It includes the selection,
binary digests, measurements, JSON plans, pgbench logs, receipts and report.
A run that stops early leaves a pending marker that withholds previous passes
for this subject. Fix the problem and rerun. Prior measured failures remain
visible on the same subject. The collector trusts the release directory
and uses its revision label as an operator assertion. Verify its provenance
independently before use. See the [rehearsal record](../../docs/research-log/2026-12-14-postgresql-release-rehearsal.md).

## Replay a local decision

The runner writes the [handbook ledger](../../standards/README.md)
at the path printed by `git rev-parse --git-path postgres-review/history.json`.
Keep the evidence outside tracked files. Use one row per decision with
`slug`, ISO `date`, relative `subject` and `receipt` paths beside the ledger and
`edition` equal to the SHA-256 of the six-field clause file. The subject file
contains the full commit ID or `tree-` followed by the staged Git tree ID,
then one newline. A commit gets its own decision. Use
[seikika-verify measure](../../verification/README.md) with the corresponding
`standards/postgres-*.contract.yaml` as `--profile`. A reviewed producer emits
the contract ID as `predicateType` and the observed facts as `predicate`.
Aggregate the agreed matrix before claiming a pass. Preserve confirmed
violations in partial runs. Keep the matrix,
operator approval, sanitized raw measurements and reviewer notes with the receipt.

[The adapter](collect.py) reuses handbook verification and inspection rules.
Stale editions, future observations and different revisions cannot grant credit.
A matching failure survives a later pass. Missing or malformed ledger references
can stop collection. Inspect a receipt with `python3 -B verification/guide show postgres-upgrade` using
`--history` and the same ledger. Local trust assumes the operator controls
the files. A commit digest alone cannot authenticate a run or its workload.
For shared CI use independently approved profiles, signed receipts, a fresh
challenge and a [trusted roster](../../integrations/portal/README.md).
Never publish raw query text, plans with private literals, credentials or dumps.

## Adoption

Keep the existing contract checks. Run the rehearsal on trusted review
branches. Record a fresh baseline before broadening release support or
changing hardware, data scale, role configuration or recovery method. Calibrate budgets from
repeatable measurements and require [producer qualification](../../standards/producer.guide.yaml)
before considering any new gate. See the [baseline, tool trial and primary sources](../../docs/research-log/2026-12-14-postgresql-standards-and-tools.md).
