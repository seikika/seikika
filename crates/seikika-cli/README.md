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

## Query a checkout and live tools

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

Use `--explain` to see the tables and optimized DataFusion plan before any reads.
The CLI accepts a single read query with a limited set of functions.
Use distinct column names and an explicit `ORDER BY` for repeatable results.
Fields, provenance and other nested values are JSON text. For example,
`fields->>'tier'` reads the tier. The existing `seikika query` still accepts CEL.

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
an incomplete live read. Exit code 2 indicates an invalid request or a source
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
- `--workspace PATH` lists tracked paths in a Git checkout.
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
nonzero exit code on failure or incomplete data. Every row must include
every declared column. Values can be `text`, `integer` (signed 64-bit),
`boolean` or null. The CLI discards extra fields. Use lowercase names that
start with a letter and contain only letters, digits and underscores.

**Only use trusted definitions and read-only credentials.** The program
runs with your local permissions. It inherits `PATH` and any variables you
list in `env`. Keep secrets out of command arguments. Seikika passes the
arguments directly and never inserts SQL from the caller. Put remote
filters in the fixed command. DataFusion applies local filters and joins
after the read. The HTTP budget and cache do not cover external programs.

`--tables` and `--explain` read definitions without running commands. Each
table in the optimized plan runs once, even for a self-join. Each command
has 60 seconds to return up to 16 MiB and 100,000 rows. Captures include
the declared schemas and returned columns. They omit command details.
`--replay` and `--from` work without definitions or credentials.

### Compare the SQL engines

SQLite won all four workloads under the [10% rule](../../benchmark/proposals.json)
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

To repeat the comparison on Linux, start at the repository root with the
project toolchain installed. Use a fresh directory for the SQLite checkout.

```sh
git worktree add --detach ../seikika-sqlite d0ca13b0
(
  cd ../seikika-sqlite &&
    pnpm install --frozen-lockfile &&
    pnpm build &&
    cargo build --locked -p seikika-cli
)
pnpm install --frozen-lockfile
pnpm build
cargo build --locked -p seikika-cli --bin seikika --example sql_benchmark
target/debug/examples/sql_benchmark --controls | diff - benchmark/sql-controls.json
target/debug/examples/sql_benchmark ../seikika-sqlite/target/debug/seikika \
  target/debug/seikika > /tmp/sql-results.json
```
