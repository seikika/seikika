# Federated catalog capacity on PostgreSQL

*About the box. This experiment measures Seikika's served catalog and report federation.*

Use [catalog_load.py](catalog_load.py) to measure which catalog sizes a runner can serve
within the budgets below. See the [first Codex Cloud run](../../docs/research-log/2026-12-08-federated-catalog-capacity-on-postgresql.md).
The [publication load experiment](README.md) covers mixed writes, refresh contention and
database outages. The [PostgreSQL capacity experiment](POSTGRES.md) measures the
underlying storage and read paths directly. The
[initiative handoff](../../docs/research-log/2026-12-08-federation-performance-initiative-handoff.md)
links the archived evidence and follow-up experiments.

## Run it

Use Linux, an unprivileged shell, Python 3.11+, Node 24, PostgreSQL 16 server and client
binaries, Chromium or Chrome, OpenFGA and oha. The harness starts and removes its own
loopback cluster. It does not read `DATABASE_URL` or use an existing database.

At the checkout root, build the embedded UI and CLI. If your runner image already has the
tools, use their installed paths. The paths below work on a standard Ubuntu PostgreSQL 16
install. Set `PGBIN` to the directory with `initdb`, `pg_ctl`, `createdb`, `postgres` and
`psql` on other images. The dependency setup belongs in the runner image or its setup
phase on Codex, Claude Code and Cursor. The GitHub Actions workflow includes its own setup.

```sh
corepack enable pnpm
pnpm install --frozen-lockfile
ASTRO_TELEMETRY_DISABLED=1 pnpm build
cargo build --release --locked -p seikika-cli

tools_dir="$(mktemp -d)"
scripts/ci-tools.sh "$tools_dir" openfga
cargo install --locked --root "$tools_dir" oha --version 1.14.0
npm ci --prefix experiments/federation-load/browser-tools --no-audit --no-fund --ignore-scripts

export PGBIN=/usr/lib/postgresql/16/bin
export SEIKIKA_OPENFGA_BIN="$tools_dir/openfga"
export OHA="$tools_dir/bin/oha"
export LIGHTHOUSE_TOOLS="$PWD/experiments/federation-load/browser-tools"
export CHROME_PATH="$(command -v chromium || command -v google-chrome)"

python3 experiments/federation-load/catalog_load.py --profile smoke --runner my-runner \
  --out /tmp/catalog-smoke
python3 experiments/federation-load/catalog_load.py --profile scale --runner my-runner \
  --out /tmp/catalog-scale
```

The output directory must be new. `--binary` or `SEIKIKA_BIN` selects a prebuilt CLI.
Pass `--revision` with its source commit when comparing builds from different checkouts.
For a debug build, pass `--build debug` so the artifact records it. Use
`CHROME_NO_SANDBOX=1` only if Chromium needs it in an isolated runner. In a custom
sweep, change one axis at a time. For example, `--fields 512` widens the record,
`--visible-fields 50` widens the grid, and `--extra-kinds 128` grows the shared kind
catalog. Raise `--report-rate` or `--query-rate` in a separate run to find a request-rate
limit at a fixed row count. Use `--tiers 256,512,768,1024,1536,2048` to bracket a boundary and
`--continue-after-breach` to collect data past a latency breach. The run stops when
the parent rejects a publication for size because larger tiers cannot render that grid.

## Workload and budgets

- Four live portals form `root → division → primary` and `root → peer`. Each has its own
  database in one PostgreSQL 16 cluster. Each portal uses OpenFGA on Postgres. Parents
  use report-scoped credentials and fetch live HTTP publications at 2-second intervals.
  Seikika's unrelated in-image connectors are off. Rust and OpenFGA worker pools
  are capped at two threads per process, and Postgres uses 128 MiB of shared buffers
  with JIT off.
- Connector NDJSON ingest writes deterministic typed and 80%-populated extra fields
  into the ordinary shared raw-record store. Three quarters of Service rows land on
  `primary`. A fixed 24 Probe rows and eight rows per auxiliary kind land on each leaf.
  The harness checks store provenance, input versions, per-kind counts and a wide row
  before it times each tier. Dataset values are seeded and observation timestamps are current.
- oha schedules fixed arrivals with latency correction. The root gets full report reads
  at 10 requests/s. A filtered Service query at 15 requests/s runs alongside 20 Probe
  reads/s on `primary`, with Probe also measured alone at 20 requests/s. The harness
  checks response shape before load and tracks status codes, errors, percentiles and
  delivered throughput during load.
- Lighthouse audits the embedded desktop UI in fresh Chromium profiles under the runner's
  actual CPU and network conditions. The route opens the whole federation's Service
  grid with a saved Source → Region → Team grouping. The harness waits for the expected
  number of rows and all three grouping levels, then opens a group at each level and
  verifies that a leaf appears. Use grid-ready time for the data-dependent navigation
  and expansion time for interaction. Lighthouse score, LCP, TBT, document TTFB and
  the report fetch timings help diagnose those measurements. The browser runs after
  the HTTP load windows.

| Budget | Passing value |
| --- | --- |
| HTTP health | Every request succeeds and at least 90% of scheduled arrivals finish |
| Root report, p95 | ≤ 500 ms |
| Filtered Service query, p95 | ≤ 300 ms |
| Probe reads, idle and busy p95 | ≤ 100 ms each |
| Browser navigation | Median grid-ready time ≤ 2,500 ms |
| Browser interaction | Median of each run's slowest group expansion ≤ 500 ms |

Smoke uses 256 Service rows, 64 additional fields, four seconds per HTTP window and
one browser navigation. Scale uses 256 additional fields and stages from 256 to 32,768
Service rows, ten seconds per HTTP window and three browser navigations per tier. Both
default to eight auxiliary kinds and five extra visible grid columns. The budgets are
engineering thresholds for this workload. Use additional repetitions for decisions close
to a threshold.

## Compare and retain results

`results.json` records the source revision, CLI digest, tool versions, CPU affinity and
cgroup limits, workload, publication sizes, sampled Seikika RSS, PostgreSQL database
sizes and counters, latency budgets, and the outcome of every attempted tier. The tier
directories contain raw oha JSON and Lighthouse JSON and HTML. The largest passing tier
and first failing tier bracket capacity. A sweep where every tier passes establishes
a lower bound. A startup or unexpected publication error exits nonzero and keeps the
partial report and logs. Scale treats a measured budget or size breach as a completed
experiment. Smoke exits nonzero on either breach.

Archive a green smoke run on the runner class used for comparisons. Run the same
profile on a candidate with `--reference /path/to/reference/results.json`. The
comparison requires matching workload, budgets, runtime tools, runner fingerprint and
build profile. A previously passing tier must still pass. A latency increase larger than
25% and the absolute noise floor also fails the comparison. The floors are 50 ms for
the root report p95, 10 ms for the other HTTP percentiles, 250 ms for grid-ready time,
and 100 ms for group expansion. These are initial tolerances for shared runners.
Keep the reference fixed across candidates and advance it after a verified
improvement. Repeat close calls on the same runner class before changing the
reference.

[GitHub Actions](../../.github/workflows/federated-catalog-load.yml) archives a weekly
scale sweep past latency breaches and offers an on-demand smoke gate. For an additional short gate, compare
two matching smoke artifacts with the reference flag in the runner that owns the
baseline. Use the artifact metadata when comparing reports from Codex, Claude Code,
Cursor and GitHub Actions. Each shares CPU and memory between the database, portals,
browser and load generator, so hardware-specific limits belong with their runner.

The grid consumes complete report publications. The entity API evaluates this filter
against the published snapshot and the backend records inputs and publication state in
PostgreSQL. Rising report bytes, browser time, or a publication size error point to
different work than rising SQL time. Use the separately reported recompute and Postgres
counters when deciding whether to investigate indexes.

## Tool references

- [oha arrival pacing and latency correction](https://github.com/hatoo/oha/tree/v1.14.0)
- [Lighthouse performance scoring](https://developer.chrome.com/docs/lighthouse/performance/performance-scoring)
- [PostgreSQL statistics views](https://www.postgresql.org/docs/16/monitoring-stats.html)
