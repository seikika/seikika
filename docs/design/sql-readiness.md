# Qualify a SQL rollout

*Status:* The checkout checks run in CI. Production use still requires
capacity and authorization checks on the intended release deployment.

The maintainer team owns the checkout checks. An operator owns the decision to
use a specific binary, query, identity and set of providers. Start with a
read-only job on an isolated worker. A passing query establishes a result for
the observed inputs. It cannot establish that a principal saw every subject.

## Check the checkout

From a trusted checkout with the project's prerequisites installed, build the
CLI and runner together. Keep the working directory at the repository root.
The [SQL portal](../../.seikika/sql/seikika.yaml) runs the example binary under
`target/debug`. Rebuild after any source change. Keep that directory private.

```sh
cargo build --locked -p seikika-cli --bin seikika --example sql_readiness \
  --example sql_benchmark --example sql_batch_benchmark
export PATH="$PWD/target/debug:$PATH"
cargo test --locked -p seikika-cli --bin seikika --test sql
seikika validate .seikika/sql
seikika test .seikika/sql
seikika report .seikika/sql
seikika assess check .seikika/sql
```

After building the checkout, use `mise run test:sql` to repeat the CI
checks locally. It tests the portal fixtures, checks the Git index for
Cargo.toml and requires all six probe results.

The [probe](../../crates/seikika-cli/examples/sql_readiness.rs) queries this
repository's Git index and Assessment entities. It checks the passing and
failing benchmark proposals in one batch, migrates real SQLite evidence,
rejects a changed verdict, refuses disallowed statements, exhausts a zero
request budget and checks a marker against the metrics event. It emits the
decisions and a digest of inputs to the review. Missing probe output is an
error. The digest covers the SQL implementation, tests, dependency lock,
CLI entry point, probe, benchmark harnesses, acceptance scripts, portal
checks, staging code and Acme input files. Record the exact binary and
image digests separately for each deployment.

Gate the six [rules](../../.seikika/sql/standards.yaml) with an explicit list of
expected cards. A query that groups only the received rules could silently
lose an entire card.

```sh
seikika sql --portal .seikika/sql --live --standard sql-readiness --metrics "
  WITH cards AS (
    SELECT 'sql-correctness' AS name UNION ALL SELECT 'sql-safety'
  )
  SELECT name AS subject, count(a.rule) = 3
    AND sum(CASE WHEN a.outcome = 'pass' THEN 1 ELSE 0 END) = 3 AS passed
  FROM cards c LEFT JOIN standards.assessments a
    ON a.standard = c.name AND a.subject = 'sql:engine'
  GROUP BY name ORDER BY name"
```

Expect two passes and exit 0. Exercise the gate without `--live` by replacing
`sql:engine` with `sql:healthy`, then `sql:partial`, `sql:broken` and
`sql:absent`. Only the healthy fixture should pass. The last three should
exit 1. An execution error exits 2. Stop on either nonzero status.

For a source build with `--checks`, compare each rule directly against
the [shadow definition](../../.seikika/sql/shadow.yaml). Keep the native
job as the decision maker. Review the plan first, then record all six
outcomes. Missing grant flags identify the command-line inputs still
needed. They do not validate credentials or upstream visibility.

```sh
seikika sql --portal .seikika/sql --live --budget 0 \
  --checks .seikika/sql/shadow.yaml --explain
seikika sql --portal .seikika/sql --live --budget 0 \
  --checks .seikika/sql/shadow.yaml --metrics
```

Expect one subject, six passes and no direct HTTP reads. The fixture run
without `--live` has 18 decisions including failures and exits 1. Check
the metric's `decisions` object for pass, fail, unknown and missing counts.
Missing is a subset of unknown. Check `incomplete` for empty scope or
incomplete evidence. An execution error can occur before any decisions.

Review federation and capacity separately. Start from a fresh brief.

```sh
seikika assess brief sql:engine --portal .seikika/sql --rubric sql-rollout -o json
```

Have a reviewer inspect the evidence, fill in the returned template, save
it at the specified path and rerun `seikika assess check .seikika/sql`.
Read both verdicts. A fresh assessment can still say `unsure`. Hold promotion
on any missing, stale, failing or uncertain criterion. Recheck on changes to
the build, limits, credentials or inputs, even when the digest is unchanged.

## Enforce the Linux size and compatibility budgets

Run `mise run check:release-build` with the embedded UI built. It compiles
each CLI with Cargo's locked `dist` profile, executes the selected engines
and tests the gate with boundary cases. The GNU Linux x86-64 budgets
use decimal bytes.

| Artifact | Maximum bytes |
| --- | ---: |
| Query-only executable | 30,000,000 |
| Standard executable | 52,000,000 |
| Complete executable with both engines | 100,000,000 |
| Standard tar.xz including documentation and license | 15,000,000 |

The [standard binary profile](../research-log/2027-01-01-standard-size.md)
breaks down the linked bytes and compares full LTO with ThinLTO. Allow
extra link time for distribution builds. Test the exact archive you plan
to ship because a small download can still contain an oversized executable.

The release-build job runs for relevant pull requests, merge groups and
main. Its pinned 0.22.0 executable supplies the command and MCP contracts,
fixture results and original capture for comparison. A changed answer,
missing argument or missing tool blocks the check. The timing check also
blocks a slowdown over both 20% and 2 ms in at least 36 of 48 paired
launches on any measured command. This catches sustained losses while
tolerating isolated pauses. Inspect smaller changes and throughput on
an idle release host before attributing a slowdown to a change. Follow
the [paired procedure](../../experiments/sql-adoption/README.md#decide-what-to-install)
to repeat it. To use the same comparison locally, export
`SEIKIKA_BASELINE_022` as the path to the verified official executable.
The Node harness independently checks its SHA-256.

The release workflow checks the actual GNU Linux archive before attestation,
including an archive restored from a preparation job. Test a downloaded
artifact with `bash scripts/check-cli-size.sh archive FILE.tar.xz`. Other
architectures need their own measurements. For a private symbol build,
use the same revision, locked toolchain and features, set
`CARGO_PROFILE_DIST_STRIP=none` and run the dist-profile build. Save
`objcopy --only-keep-debug target/dist/seikika seikika.debug` output with
the matching binary and build ID in restricted storage. Verify build IDs
before using symbols for a crash. Do not put symbol files in the download.

Exercise both planners and check cross-engine replay before promotion.

```sh
cargo test --locked -p seikika-cli --no-default-features --test sql_core
cargo test --locked -p seikika-cli --features datafusion-engine --test sql_core --test sql
SEIKIKA_SQL_ENGINE=datafusion cargo test --locked -p seikika-cli \
  --features datafusion-engine --bin seikika --test sql
```

The compact engine uses bundled SQLite through rusqlite 0.43.0 for
authorizers, scalar functions and deadline checks. SQLite is in the
public domain. The rusqlite and libsqlite3-sys MIT grants permit
redistribution with their notices. The two fallible iterator dependencies
also offer MIT terms. The shared parser is the already locked Apache-2.0
sqlparser 0.63 used by DataFusion. Keep its upstream license and notices
when distributing. See the [CLI notices](../../crates/seikika-cli/README.md#sqlite-notices).

## Test the boundaries

- Run `scripts/m3-acceptance.sh` with a disposable PostgreSQL cluster and
  OpenFGA. Set `PGBIN`, `SEIKIKA_OPENFGA_BIN` and a **new, empty** `PGDIR`.
  The script replaces that directory. Use a process supervisor that reaps
  children in a container. Run `scripts/tool-panels-acceptance.sh` for stored
  and live panels. Both scripts use loopback fixtures.
- In staging, verify the intended identities with two separate child
  deployments. Check a shared ID, distinct snapshots, a restricted reader,
  a denied request and revocation. Keep the alias and snapshot in joins.
  Test against an independently known list of visible subjects. A successful
  filtered response can legitimately omit inaccessible subjects.
- Use trusted endpoints and definitions, scoped read-only credentials,
  an isolated process and restricted network egress. Review external command
  arguments, environment grants, paging and failure behavior. SQL cannot
  inspect what a program omitted from an otherwise valid JSON array.
  Reject incomplete responses in the adapter. Keep secrets out of argv.
- Exercise the [migration procedure](../../crates/seikika-cli/README.md#migrate-a-sqlite-capture)
  on ordered passing, failing, empty and incomplete cases. Compare every
  subject, outcome, row order, exit code and observation. Preserve immutable
  originals. Captures can contain the whole authorized input. Restrict access,
  retention and backups like the original service data. A digest detects
  accidental changes. It provides no proof of who supplied the file.

## Exercise the staging pair

Use the [Cloudflare runbook](../../examples/cloudflare-containers/sql-staging/README.md)
for a bounded release trial with the Acme example. Start with the previous
release. Verify both Workers before replacing the image. Use separate
credentials, check the new image digest and rotate both secrets. Run the
client tests from a host outside the Workers. Confirm that the old secrets
fail on their original origins. Do this without a cache.

Expect five rows from the full child and two from the restricted child.
Check both copies of Payments and Checkout. Each copy must keep its own
portal and snapshot. Replaying the resulting capture offline must produce
the same seven rows. A valid first child followed by a denied second child
must produce no rows and exit 2. Keep the local OpenFGA tests in the suite.
The staging example enforces a fixed visibility list and cannot exercise
the production authorization graph.

For a longer trial, repeat the 100-request check in consecutive windows.
Record every window, including errors. Include the first request after
sleep in the cold measurements. Measure the container cgroup alongside
process memory. The SQL timing event excludes startup and HTTP transit.
Require the exact subject list even when timings pass.

## Decide whether to promote

Before the trial, record the target concurrency, latency percentiles, peak
memory, request limits and maximum acceptable evidence age. Run the
[paired comparisons](../../crates/seikika-cli/README.md#compare-the-sql-engines)
and a sustained test on the intended release workers. Include representative
page counts, response sizes, slow children and rate limits. Test cold starts
and warm caches separately. Check the worker's total memory and its process
tree. The DataFusion pool covers only some allocations. Set an outer deadline
and a memory limit that also cover connectors and subprocesses.

Start with a shadow run on frozen inputs. Use one read-only job as a canary
while the existing job remains authoritative. Compare a complete scheduling
cycle, including errors. Keep actions and enforcement disabled until all
comparisons and reviews pass. Expand one workload at a time.

Collect the exit code and only the JSON event where `event` equals
`seikika.sql.v1` from stderr. Keep stdout and other diagnostics private.
Track success, failed decisions and execution errors separately. Alert on
a missing event after the outer deadline, authorization failures, incomplete
evidence, unexpected reads, latency or memory above the declared limits,
and any difference in the subject list or verdict. Compare stage times,
HTTP counts and cache hits against the same workload. A cache hit can hide
a permission change. Recheck with a fresh cache and revoked credentials.

On a discrepancy, stop promotion, isolate the new evidence and restore the
pinned binary, original queries and original captures. Use current credentials
with identical or narrower grants and a separate empty cache. Revoke any
exposed credentials. Rerun the healthy and denial controls before resuming.
Escalate any visibility or verdict change to the portal owner.

For a first SQL rollout, retain the existing non-SQL job. The 0.21.0
release predates this command. The earlier staging binary built from
`511900db` can reproduce the original trial, including its limitations.
Do not use it to enforce checks on aliased live columns or redacted
child fields. Both can produce false passes in that build.

## Sources

- [Compact distributions compared with published 0.22](../research-log/2027-01-01-sql-size.md)
- [Published 0.22 staging results and adoption controls](../research-log/2026-12-31-sql-adoption.md)
- [Release and staging evidence](../research-log/2026-12-31-sql-staging.md)
- [Test record and scope](../research-log/2026-12-31-sql-rollout.md)
- [Scorecards and rollout rubric](../../.seikika/sql/standards.yaml)
- [SQL command and evidence format](../../crates/seikika-cli/src/sql.rs)
- [Benchmark tasks and thresholds](../../benchmark/proposals.json)
