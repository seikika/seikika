# Federation under load

*About the box: how Seikika serves and moves report publications between portals under
concurrent reads, writes and refreshes. See [federated storage](../../docs/design/federated-storage.md).*

**Question.** Does a federation whose layers keep their own storage (Postgres, an adapter
process, memory, git, a bucket) hold its latency, freshness and failure behavior when many
clients read at once, connectors write while people read, many parents refresh from one child,
and Postgres goes away under load?

For row and field capacity on a fully PostgreSQL-backed federation, run the
[grouped catalog experiment](CATALOG.md).

## Bars

Written before the first run (2026-12-03) and not changed after it. A release build of
`seikika`, the six-portal company of `examples/federated-storage` (Postgres 16, OpenFGA, one
SQLite adapter), oha as the load generator on the same machine.

| Bar | Load | Measure | Pass |
|---|---|---|---|
| B1 | `payments` report (Postgres, OpenFGA, a PAT), 16 connections, 10 s | p95 latency, errors | ≤ 50 ms, none |
| B2 | `company` report with a matching `If-None-Match`, 16 connections, 10 s | p95 latency of the 304s | ≤ 10 ms |
| B3 | A parent of 60 children × 400 services (9.6 MB of publications), full report, 4 connections, 10 s | p95 latency | ≤ 250 ms |
| B4 | The same parent, conditional read, 16 connections, 10 s | p95 latency | ≤ 10 ms |
| B5 | `payments` report at 16 connections while a connector writes 20 batches a second | p95 latency, errors | ≤ 2 × B1's measured p95, none |
| B6 | A write to `payments` reaching `company` (2 s refresh per hop) while `company` serves 8 connections | p95 lag over 10 writes | ≤ 6 s |
| B7 | 100 parent sources reading `payments` every second, while `payments` serves 16 connections | `payments` p95; sources fresh; parent CPU | ≤ 50 ms; all 100; ≤ 0.5 core |
| B8 | `payments` at 8 clients while its Postgres is stopped for 7 s | slowest answer during the outage; status | ≤ 3 s; every one 503 with `Retry-After`, no client timeout |
| B9 | The same, after Postgres starts again | time to the first 200 | ≤ 5 s |
| B10 | `--soak S`: mixed reads and writes for S seconds | RSS growth of each server | ≤ 15 % |

A bar that fails is published as failed. A fix is measured by running the same bars again.

## Run it

```sh
cargo build --release -p seikika-cli
cargo install --locked oha --version 1.14.0      # or OHA=/path/to/oha
SEIKIKA_OPENFGA_BIN=/path/to/openfga python3 experiments/federation-load/load.py --out results.json
```

`SEIKIKA_BIN` picks another build (the default is `target/release/seikika`); `--soak 300` adds
B10; `--only B3,B4` runs some bars. It needs what the
[acceptance cases](../../scripts/federation-storage-acceptance.py) need: PostgreSQL 16, OpenFGA,
git, Python 3 and ports 18081–18086.

## Limits

The load generator, the servers, OpenFGA and Postgres share one machine, so the numbers are a
floor for what a portal does on its own hardware, and a CPU-bound bar measures the sum. Each bar
runs once per invocation; results list the machine.

## Results

See [RESULTS.md](./RESULTS.md).
