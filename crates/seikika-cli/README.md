# seikika-cli

This package builds the `seikika` binary. Use the command line to check standards
in a repository, serve a portal, or work with its catalog and actions.

## Get started

Follow [Install Seikika](https://seikika.com/start/install/) to choose a release
or build from source. Run `seikika --version` to confirm the binary is available
and see the installed version.

- [Score a practice repository](https://seikika.com/start/quickstart/)
- [Explore a local portal](https://seikika.com/start/portal/)
- [CLI reference](https://seikika.com/start/cli/)

## Choose a query engine

Run `seikika sql --engines` to inspect the installed binary. The standard CLI
includes the portal, SQLite, federation, trusted command sources and replay.
The lightweight CLI runs SQL on its own. It skips local portal loading,
local action previews and the other top-level commands. It can still read
a served portal with `--child` and query a portal capture with `--from`.

| Build from a checkout with embedded UI assets | Cargo flags after `cargo build --locked --profile dist -p seikika-cli --bin seikika` |
| --- | --- |
| Lightweight | `--no-default-features` |
| Standard | None |
| Complete | `--features datafusion-engine` |

Each build writes `target/dist/seikika`. Copy it before building another.
The complete binary contains both engines. Switch per invocation with
`--engine sqlite` or `--engine datafusion`. The flag takes precedence over
`SEIKIKA_SQL_ENGINE`. The default is SQLite. A missing engine exits 2 before
opening sources. No build downloads or searches for an engine.

**Upgrading from 0.22**. Keep the old binary and capture. To retain the
0.22 planner, install the complete build and select DataFusion. Try a
representative capture on both engines before changing a scheduled job.

```sh
seikika sql --engine datafusion --replay "$capture"
seikika sql --engine sqlite --replay "$capture"
```

Compare exit codes, row order, column names and outcomes. Replay fails on
a changed digest. Use explicit aliases, casts, an explicit NULL sort order
and a unique final sort key. Test integer division, Unicode comparisons
and empty aggregates on your inputs. SQLite uses dynamic typing and
DataFusion uses typed columns. Use `--migrate` for a revised single check.
For checks files, compare the revised checks offline with `--from` and
review any differences before taking new live evidence. To roll back,
keep using the old binary with its original single-query captures. The
0.22 CLI cannot read version 2 checks files.

### Connect a separate engine

Use `--source NAME=FILE` for a tool that supplies rows to a join. Use
`--engine process --engine-command /absolute/path` to let a trusted executable
compute the result instead. The host checks every query against the shared
read grammar and SQLite catalog before collecting inputs. The adapter
receives the full contents of the planned physical tables, including
unprojected columns. Use a dedicated OS account and limit filesystem,
network, CPU and memory access. The process can read files as that user
and can lie about results. Never select an executable from an untrusted
checkout. An absolute path and a cleared environment provide no sandbox.

The host starts one process per statement, with no arguments or inherited
environment variables. Standard and checks evaluations repeat against
frozen inputs. `--explain` reports the host plan and invocation count without
starting the adapter. Direct live views, `catalog.services`, action previews
and offline modes are unavailable to process engines. Use physical tables
such as `catalog.entities`, `workspace.files`, federation and `byo.NAME`.
Replay a process capture with an installed built-in engine. A capture never
selects an executable.

Protocol v1 sends one UTF-8 JSON object on stdin, followed by EOF.

```json
{"version":1,"query":"SELECT n FROM byo.probe","projection":["n"],"tables":{"byo.probe":{"columns":["n"],"rows":[[7]]}}}
```

Write one object to stdout and exit 0. Return columns in projection order,
with one scalar or null per cell. The adapter must reject unsupported SQL,
partial results and ambiguous conversions. A missing completeness flag,
extra property, wrong version, column mismatch, wrong count or nonzero
exit fails the invocation. Stderr is discarded.

```json
{"version":1,"columns":["n"],"count":1,"complete":true,"rows":[[7]]}
```

Requests are limited to 64 MiB, responses to 16 MiB per invocation.
The remaining session deadline applies, with at most 60 seconds per
invocation. The session also limits decoded output to 100,000 rows and
32 MiB. See the [DuckDB example](../../examples/sql-standards/README.md#run-duckdb-as-the-engine).

## Query a checkout and live tools

**`seikika sql` is a preview.** Any part of it can change in any release:

- the names of tables and columns, and what a table holds
- the SQL dialect and its functions
- saved files, which are captures and `--source` definitions
- the JSON output, exit statuses and limits

Keep the program that wrote a capture for as long as you need to replay it.

From the repository root, put the built CLI on your path and run this example.
It uses the reference portal's fixtures. Payments should have one passing
GitHub App check and zero HTTP reads.

```sh
export PATH="$PWD/target/debug:$PATH"
seikika sql --tables
seikika sql --portal examples/reference-portal "
  SELECT s.id, s.owner, a.outcome
  FROM catalog.services s
  JOIN standards.assessments a ON a.subject = s.id
  WHERE a.standard = 'github-app-hygiene' AND s.id = 'repository:payments-api'"
```

Use `--explain` to see the tables and selected engine’s plan before any reads.
The CLI accepts a single read query with a limited set of functions.
Use distinct column names and an explicit `ORDER BY` for repeatable results.
Fields, provenance and other nested values are JSON text. For example,
`fields->>'tier'` reads the tier. The existing `seikika query` still accepts CEL.

`catalog.services` holds the entities of the kinds Repository, Service and
Component. Use `catalog.entities` for every other kind.

DataFusion uses typed columns. For simple dotted object paths, `->` returns JSON
text and `->>` or `json_extract` returns text or SQL NULL. Cast numbers before
doing arithmetic. Boolean results use 1 and 0 in the CLI output. A query from
SQLite may need casts, explicit aliases or a stable sort. Replay rejects any
change to the saved result, including row order.

### Check a standard and replay the evidence

This command checks whether Git tracks the workspace manifest. It saves the
input file list and the query to a new file in a temporary directory.
Replay checks the result digest offline. The last command asks a new question
of the same file list.
Use `evidence.results` to inspect the saved result rows and
`evidence.observations` to inspect individual GitHub and Argo CD reads.

```sh
evidence=$(mktemp -d)/tracked.json
seikika sql --workspace . --standard tracked --capture "$evidence" \
  "SELECT path AS subject, path='Cargo.toml' AS passed
   FROM workspace.files WHERE path='Cargo.toml'"
seikika sql --replay "$evidence"
seikika sql --from "$evidence" 'SELECT count(*) AS files FROM workspace.files'
```

Each standard returns one row per subject. Use 1 for pass, 0 for fail and
NULL for unknown. Return every applicable subject, including those with
missing evidence. A failed lookup makes every verdict in that query unknown.
Exit code 1 means a failed or unknown check, an empty standard population or
an incomplete live read. If any returned child entity contains a redacted
field, standards become unknown and previews stop, even when the query
omits that field. Ordinary lists still show the permitted projection.
Use simple dotted JSON object paths. Array and quoted key syntax raise
an execution error. Exit code 2 indicates an invalid request or a source
or execution error. Check the JSON `rows`, `incomplete` and `observations`.
A missing capture input stops offline evaluation.

**Keep captures private.** A capture includes whole input relations, even
rows omitted by the final filter. Its checksum detects accidental changes.
Only replay files from a trusted source. Times are Unix seconds. Each
provider observes its own state during the run. Cached observations can
predate the start time.

### Choose the sources

- `--portal PATH` reads fixtures and derives catalog rows and scorecards.
  Add `--live` only for trusted portals. It runs the portal's configured
  connectors with the same local authority as a report. The HTTP budget
  covers direct lookups and child requests only.
- `--workspace PATH` lists tracked paths in the selected Git checkout's
  index. A Git hook's exported repository and temporary index do not
  override that choice. A hook checking a partial commit may therefore
  see a different set of files from the commit.
- `--github OWNER/REPO` adds a repository. Repeat it or use
  `--github-org OWNER` to map local `repository:slug` IDs to that owner.
  Direct reads use `GITHUB_TOKEN` at api.github.com. Branch protection
  covers classic review settings. A 404 leaves the evidence unknown.
- `--argocd APP` looks up an application using `ARGOCD_URL` and optionally
  `ARGOCD_TOKEN`. Direct lookups share observations within each query.
  Supply `--cache PRIVATE_DIR --ttl 60` to reuse successful direct reads
  for up to a minute. Use a trusted directory and omit the cache when
  permissions change or a check requires fresh evidence.
- `--child east=URL` queries a served portal as the holder of
  `SEIKIKA_SQL_EAST_TOKEN`. Only configure trusted endpoints. Repeat with
  a different alias to join portals. Use HTTPS or loopback HTTP.
  For local development, `--dev-user ann` works on numeric loopback addresses.
  Use `--kind` and `--filter` for child entity lists, `--scorecard` for
  assessments and level totals, and `--panel ENTITY=NAME` for panel rows.
  A failed page or a change of snapshot during pagination stops the query.

For example, replace `YOUR_ORG` with the GitHub organization that owns
the repositories in your portal. Inspect the plan first. Remove `--explain`
to read review settings. Choose a budget that covers two reads per repository.

```sh
seikika sql --explain --portal examples/reference-portal --github-org YOUR_ORG \
  --budget 10 --standard reviews "
  SELECT s.id AS subject, b.required_approvals >= 1 AS passed
  FROM catalog.services s
  LEFT JOIN github.branch_protection b ON b.full_name = s.repository
  WHERE s.owner = 'group:payments' ORDER BY subject"
```

To preview a repair, select exactly one entity ID as `subject` and pass
`--preview-action NAME --inputs '{}'`. For a child portal, also select
its alias as `portal`. Review the preview and its blockers. Use the existing
`seikika run` commands for confirmation, approvals and verification.

### Bring your own Zero ETL tool

Use `--source NAME=FILE` for each read you want to expose as `byo.NAME`.
The file declares a fixed command and its result columns. This example runs
a second CLI process so you can try the interface without cloud credentials.

```sh
source_file=$(mktemp)
cat > "$source_file" <<'JSON'
{
  "command": ["seikika", "sql", "SELECT 'repository:payments-api' AS id, 2 AS score"],
  "columns": {"id": "text", "score": "integer"}
}
JSON
seikika sql --source checks="$source_file" --portal examples/reference-portal "
  SELECT s.id, s.owner, c.score
  FROM catalog.services s JOIN byo.checks c ON c.id = s.id"
```

Replace the command with a read from your tool. For example, with the
Steampipe GitHub plugin, adapt this definition to your organization.

```json
{
  "command": ["steampipe", "query", "select 'repository:' || name as id, archived from github_repository where organization = 'YOUR_ORG'", "--output", "json"],
  "env": ["HOME", "GITHUB_TOKEN"],
  "columns": {"id": "text", "archived": "boolean"}
}
```

For StackQL or another client, choose JSON output or use a wrapper that
returns an array of objects or an object with a `rows` array. Return a
nonzero exit code on failure or incomplete data. Seikika also rejects
reported errors, negative `ok`, `success` or `complete` flags, positive
`incomplete`, `truncated`, `hasMore` or `has_more` flags, a remaining
next-page token or cursor and mismatched `count` in a rows envelope.
Page through the entire result in the adapter. Every row must include
every declared column. Values can be `text`, `integer` (signed 64-bit),
`boolean` or null. The CLI discards extra fields. Use lowercase names that
start with a letter and contain only letters, digits and underscores.

**Only use trusted definitions and read-only credentials.** The program
runs with your local permissions. It inherits `PATH` and any variables you
list in `env`. Keep secrets out of command arguments. Seikika passes the
arguments directly and never inserts SQL from the caller. Put remote
filters in the fixed command. The selected engine applies local filters and joins
after the read. The HTTP budget and cache do not cover external programs.

`--tables` and `--explain` read definitions without running commands. Each
table in the optimized plan runs once, even for a self-join. Each command
has 60 seconds to return up to 16 MiB and 100,000 rows. Captures include
the declared schemas and returned columns. They omit command details.
`--replay` and `--from` work without definitions or credentials.

### Check every expected subject

Use `--checks FILE` in a build with this option. With 0.22, keep using
`--standard` for a single query. A checks file defines one named
standard, a scope query and 1 to 31 rules. Only command-line options grant
access to sources. Start in the repository root.

```sh
work=$(mktemp -d)
set -- --portal examples/reference-portal --budget 0 \
  --source deployments=examples/sql-standards/deployments.json \
  --checks examples/sql-standards/production.yaml
seikika sql "$@" --explain
seikika sql "$@" --metrics --capture "$work/run.json"
# The example has two failures. Expect exit 1 here and on replay.
seikika sql --replay "$work/run.json"
```

The plan lists physical tables by rule, required grant options, the number
of external SQL source commands and the shared HTTP budget and deadline.
Use `missing_grants` to find omitted flags. The plan cannot verify access
to a remote account. With `--metrics`, the event includes aggregate
decision counts, completeness and offline status without subject names.
Local portal connectors and external programs have their own permissions
and may make additional requests. Review their definitions separately.

Define the scope from a trusted inventory. Return a unique nonempty text
`subject` for each expected item, even if observations are absent.
Each rule returns that key and a `passed` column using the same values as
`--standard`. Use deterministic order. Duplicate or unexpected keys and
malformed decisions stop the run with exit 2. Missing keys generate
`unknown` with `missing: true` and mark the report incomplete. A NULL
decision also produces `unknown`. Only complete coverage with all passes
exits 0. An empty scope exits 1. Compare scope against a known inventory
because a filtered scope can hide omissions.

Read `rows` in rule order and then subject order. Match each row's
`rule` to `checks.rules[].name` for its rationale, suggested fix and
tables. The file limit is 1 MiB and the result limit is 100,000 decisions
with a separate memory guard. Names use ASCII letters, digits, dots, dashes
or underscores and fit in 128 bytes. Checks use version 2 captures which
include the definition. Use `--from FILE --checks REVISED.yaml` to try
new rules on captured relations offline. Keep the original for replay.
Single-query captures still use version 1.

See the [examples and expected decisions](../../examples/sql-standards/README.md)
for multi-provider checks, supply chain and federated governance.

### Run several queries on one snapshot

Use a batch when a report needs several reads of the same inputs. A batch
holds the catalog and each tool's response for this process. It plans every
query before requesting data. It runs them in file order. One query cannot
change the sources, credentials or budget of the next.

```sh
work=$(mktemp -d)
cat > "$work/queries.json" <<'JSON'
[
  "SELECT count(*) AS entities FROM catalog.entities",
  "SELECT owner FROM catalog.services WHERE id='repository:payments-api'"
]
JSON
seikika sql --portal examples/reference-portal --metrics \
  --batch "$work/queries.json" 2>"$work/events"
```

Expect `results` to contain two arrays, first 21 entities and then
`group:payments`. Use `--explain` with the same file to see every plan and
their combined table list. Use `--from` for an offline batch. A batch accepts
1 to 32 queries in a JSON file up to 1 MiB. Standards, captures, replay and
action previews each take one query. A command failure stops the batch.
Check `incomplete` even when a result array is empty.

### Migrate a SQLite capture

Keep a private copy of your old binary, query and evidence. Run
`seikika sql --engine datafusion --replay FILE` in the complete build first. An exact match means no
migration is necessary. If your query uses a SQLite function, translate it
and validate the replacement offline. The following example uses an actual
SQLite capture from the test suite.

```sh
old=crates/seikika-cli/tests/fixtures/sqlite-v1.json
new=$(mktemp -d)/check.json
sql="SELECT 'repository:payments-api' AS subject, coalesce(NULL,1) AS passed"
seikika sql --migrate "$old" --capture "$new" "$sql"
seikika sql --replay "$new"
```

The original uses `ifnull`. Both commands above should print a passing
`legacy` check with zero HTTP reads. A mismatch exits 2 without creating
the file. Migration copies the snapshot and standard, records the original
capture digest as `migrated_from` and compares the full ordered result.
A failed or unknown standard still exits 1 on an exact match. Verify other
representative snapshots before switching scheduled jobs.

| SQLite usage | DataFusion guidance |
| --- | --- |
| `ifnull(a,b)` or `iif(p,a,b)` | Use `coalesce(a,b)` or `CASE WHEN p THEN a ELSE b END`. |
| Numeric JSON | Use `CAST(fields->>'priority' AS BIGINT)`. |
| Filter using an integer flag | Write `archived = 1`. |
| `group_concat` | Use `string_agg` with a separator and explicit ordering. |
| Implicit column names or row order | Alias expressions and order by a unique key. |
| SQLite query plan rows | Read the optimized logical plan string under `plan`. |

Keep the old files for rollback. Older binaries cannot read every new
capture. Rebuild caches after changing versions. Treat the cache directory
as private and trusted. A checksum cannot authenticate evidence.

### Join two served portals

Set `EAST_URL` and `WEST_URL` to trusted HTTPS origins. Give each alias its
own read credential through `SEIKIKA_SQL_EAST_TOKEN` and
`SEIKIKA_SQL_WEST_TOKEN`. Both portals must publish the named scorecard.
This example assumes the `ownership` scorecard from the reference portal.

```sh
seikika sql --child east="$EAST_URL" --child west="$WEST_URL" \
  --scorecard ownership --budget 10 --metrics "
  SELECT e.portal, e.snapshot, e.id, a.level
  FROM federation.entities e
  JOIN federation.assessments a
    ON e.portal = a.portal AND e.snapshot = a.snapshot AND e.id = a.subject
  ORDER BY e.portal, e.id"
```

One child can have the same subject ID as another. Keep the alias in joins
and standard subject keys. Compare snapshots within each child. Children
publish independently. A panel can have a separate observation time.
A duplicate key, mixed page versions, invalid cursor or count mismatch
stops acquisition. Hidden assessment details make the result incomplete
and standard outcomes unknown. Request the minimum visibility you need,
or use `federation.levels` for totals when details are unavailable.

### Monitor and limit a run

`--metrics` emits a `seikika.sql.v1` JSON event on stderr after argument
parsing. Collect only that event. Other diagnostics can contain user input.
Alert on `status=error`, a rise in `observation_errors` or a sustained
increase in `elapsed_us`. Use `last_stage` and `stages_us` to distinguish
planning, acquisition, execution and offline verification. Direct lookups
can happen during execution. Compare `http_reads`, `http_bytes` and
`cache_hits` with their usual values. External tools have their own logs
and request budgets. A replay retains the original observation metadata.

The default `--timeout 60` shares a deadline across queries and external
commands. Choose 1 to 600 seconds. A child request has at most 45 seconds
to allow for cold starts. Other HTTP requests have at most 12 seconds and
external commands have at most 60. Synchronous planning, local connectors,
Git, cleanup and output can outlast the deadline. Set an outer process
deadline and OS memory limit for scheduled runs.

| Resource | Limit |
| --- | --- |
| SQL text and distinct output columns | 64 KiB per query and 128 columns |
| Result rows and encoded row bytes | 100,000 rows and 32 MiB across a batch |
| Capture file | 64 MiB |
| Built-in HTTP reads | 50 by default, at most 10,000 |
| HTTP response bytes | 8 MiB per response, 64 MiB combined |
| External program stdout | 16 MiB per program, 64 MiB combined |
| DataFusion execution pool | 256 MiB, disk spill disabled |

The execution pool excludes source snapshots, process overhead and some
intermediate allocations. Run trusted queries only. Use an isolated worker
with read-only access to approved inputs and restricted network access.
Keep arbitrary SQL and executable source definitions away from shared
request handlers.

### Compare the SQL engines

### Initial development build

At revision `28807b8f`, SQLite won all four workloads under the [10% rule](../../benchmark/proposals.json)
for `sql-engines`. Both engines returned the expected rows and made exactly one
request for the selected app and none for the other workloads. The results
cover the whole CLI, including startup and input collection. They say little
about repeated queries in a long-running service.

| Workload | SQLite ms | DataFusion ms | Change | SQLite MiB | DataFusion MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Start and select 1 | 47.3 | 71.8 | +52% | 56.0 | 121.5 |
| Join Payments to assessments | 368.5 | 418.0 | +13% | 82.4 | 160.7 |
| Join 20,000 tracked paths to themselves | 139.9 | 159.3 | +14% | 67.8 | 161.6 |
| Select one of 100 Argo CD keys | 44.6 | 95.3 | +114% | 63.0 | 135.8 |

Each cell reports a median across eight fresh processes on Linux x86-64
(AMD EPYC 9V74, four CPUs of quota, 16 GiB of memory, Rust 1.97.0).
The harness alternated the order within pairs after one warmup per engine
and workload. It sampled the CLI process's peak resident memory from
`/proc` with a 500 microsecond delay between samples. Sampling can miss peaks.
The binaries were 315,564,552 bytes for SQLite and 789,316,280 bytes for
DataFusion. Both used Cargo's development profile with line tables.

See [raw samples and binary hashes](../../benchmark/sql-results.json) for
the spread. Some runs took several times the median. This small comparison
uses a warm filesystem and a loopback fixture. It cannot establish statistical
significance, release performance or latency against a production service.

To compare the engines on Linux, build the complete CLI at one revision.
Pass it twice so both arms share the same frontend. The harness selects
each engine explicitly and rejects a response with missing or incorrect
engine metadata. For a [release comparison with 0.22.0](../../experiments/sql-adoption/README.md),
use the packaging benchmark.

```sh
pnpm install --frozen-lockfile
pnpm build
cargo build --locked -p seikika-cli --features datafusion-engine --bin seikika --example sql_benchmark
target/debug/examples/sql_benchmark --controls | diff - benchmark/sql-controls.json
target/debug/examples/sql_benchmark target/debug/seikika target/debug/seikika > /tmp/sql-results.json
```

### Follow-up after profiling

The [follow-up run](../../benchmark/sql-followup.json) kept the SQLite
binary and protocol. The updated CLI delays HTTP setup until a request,
skips a second logical optimization pass and shares Arrow path buffers
across full scans of the same checkout.

| Development build | SQLite ms | DataFusion ms | Change | SQLite MiB | DataFusion MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Start and select 1 | 37.4 | 40.9 | +9% | 52.0 | 118.4 |
| Join Payments to assessments | 557.8 | 431.2 | −23% | 79.5 | 155.6 |
| Join 20,000 tracked paths to themselves | 105.3 | 102.0 | −3% | 63.4 | 153.2 |
| Select one of 100 Argo CD keys | 36.0 | 62.5 | +73% | 58.1 | 135.4 |

With the same 10% rule, startup and workspace tied, DataFusion won the
catalog join and SQLite won the keyed lookup. DataFusion used more memory
throughout. Even the unchanged SQLite binary varied across runs. Compare
engines within a run. These samples cannot isolate each code change.

The separate [batch experiment](../../benchmark/sql-batch-results.json)
used the same DataFusion binary in both arms. Four reads of unchanged
reference fixtures took a median 2,209 ms in separate processes and
447 ms as a batch. This 80% reduction cleared the registered 25% threshold.
The harness verified the entity count, Payments owner, GitHub App decision
and relation count with zero HTTP reads. It alternated the order over eight
pairs after one warmup pair. Only batch reads share a snapshot.

```sh
cargo build --locked -p seikika-cli --bin seikika --example sql_batch_benchmark
target/debug/examples/sql_batch_benchmark --controls | diff - benchmark/sql-batch-controls.json
target/debug/examples/sql_batch_benchmark target/debug/seikika
```

See the [rollout checks](../../docs/design/sql-readiness.md) for the
maintainer portal, canary procedure and rollback instructions.

### Release performance

The [release comparison](../../benchmark/sql-release.json) repeated the four
workloads on the same host with Cargo's release profile. The registered
experiments specify development builds. Treat these additional measurements
as diagnostics. They include startup, input reads and output.

| Release build | SQLite ms | DataFusion ms | Change | SQLite MiB | DataFusion MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Start and select 1 | 9.04 | 12.54 | +39% | 24.4 | 55.1 |
| Join Payments to assessments | 30.91 | 39.58 | +28% | 46.8 | 83.3 |
| Join 20,000 tracked paths to themselves | 29.09 | 24.50 | −16% | 34.2 | 81.3 |
| Select one of 100 Argo CD keys | 9.02 | 15.73 | +75% | 26.1 | 63.8 |

SQLite was faster for three single queries and used less resident memory
for all four. The DataFusion executable was 177,279,448 bytes. SQLite was
77,350,632 bytes. Allow for that cost when sizing workers. Use a batch when
the report can share a snapshot. The [release batch](../../benchmark/sql-release-batch.json)
took 37.77 ms for four reads compared with 159.05 ms separately, a 76% reduction.

To compare optimized engines after preparing the workspace above, run

```sh
cargo build --locked -p seikika-cli --example sql_batch_benchmark
cargo build --release --locked -p seikika-cli --bin seikika --features datafusion-engine
target/debug/examples/sql_benchmark target/release/seikika target/release/seikika > /tmp/sql-release.json
SEIKIKA_SQL_ENGINE=datafusion target/debug/examples/sql_batch_benchmark target/release/seikika
```

A [four-worker check](../../benchmark/sql-release-load.json) started 100 fresh
DataFusion processes in groups of up to four. All batches returned the exact
four expected results and reported zero HTTP reads. Median SQL event time
was 58.7 ms and the 95th percentile was 134.6 ms. Event time excludes process
startup. The entire run took 2.72 seconds. A short local run cannot establish
sustained throughput, remote API latency or safe tenant concurrency.

### After reducing SQL startup work

We repeated the same release comparisons after narrowing SQL command parsing,
session setup and table registration and sharing Arrow path buffers. Each
cell gives the medians from two separate runs, in order. Compare engines
within a run. Samples include process startup and use warm filesystem caches.
Peak resident memory comes from sampling the CLI process on Linux.

| Query | SQLite ms | DataFusion ms | SQLite MiB | DataFusion MiB |
| --- | ---: | ---: | ---: | ---: |
| Select 1 | 11.67 / 9.92 | 12.25 / 8.85 | 23.6 / 23.7 | 50.8 / 51.0 |
| Catalog join | 64.58 / 36.64 | 66.44 / 32.51 | 44.9 / 44.9 | 80.0 / 80.2 |
| Workspace join | 35.64 / 32.33 | 25.02 / 18.38 | 32.7 / 32.8 | 72.0 / 72.0 |
| One Argo CD key | 9.93 / 12.18 | 11.59 / 14.64 | 24.6 / 24.6 | 56.4 / 56.7 |

The [first run](../../benchmark/sql-candidate.json) and
[repeat](../../benchmark/sql-candidate-repeat.json) agree on the workspace
advantage and the keyed lookup penalty. Startup and catalog order changed.
SQLite used less memory in every comparison. In a separate
[paired comparison](../../benchmark/sql-previous.json) and its
[repeat](../../benchmark/sql-previous-repeat.json), the new CLI started
44–47% faster than the previous DataFusion release. The largest resident
memory savings came from the workspace join, about 6–7 MiB. The executable
shrank from 177,279,448 to 161,179,344 bytes.

Four queries shared one snapshot in
[47.40 ms](../../benchmark/sql-candidate-batch.json) and
[36.82 ms](../../benchmark/sql-candidate-batch-repeat.json), compared with
187.14 and 144.19 ms in separate processes. All
[100 local batches](../../benchmark/sql-candidate-load.json) passed in
1.45 seconds with four workers. The 95th percentile SQL event took 59.9 ms.
See the [staging record](../../docs/research-log/2026-12-31-sql-staging.md)
for end-to-end measurements, deployment limits and remaining work.

## SQLite notices

The SQLite bindings and their two fallible iterator dependencies use the MIT license.

```text
Copyright (c) 2015 The rust-openssl-verify Developers
Copyright (c) 2016 The fallible-streaming-iterator Developers
Copyright (c) 2014 The rusqlite developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

```
