# PostgreSQL capacity on Seikika's catalog schema

[postgres_load.py](postgres_load.py) measures the database directly. It creates a
disposable PostgreSQL cluster, applies the checkout's Seikika migrations, and
loads deterministic catalog records into the real `seikika.raw_records` table.
The federation, HTTP, OpenFGA and browser budgets belong to the
[served catalog experiment](CATALOG.md).

## Run it

Use an unprivileged Linux account, Python 3.11 or later, and PostgreSQL 16 server
and client binaries, including `pgbench`. From the checkout root, set `PGBIN` if
the binaries live outside `/usr/lib/postgresql/16/bin`.

```sh
python3 experiments/federation-load/postgres_load.py \
  --tiers 16384,65536,262144,524288 --clients 1,4,16,32 --seconds 6 \
  --out /tmp/seikika-postgres-capacity
python3 experiments/federation-load/postgres_load.py \
  --jsonb-boundary --out /tmp/seikika-postgres-jsonb
```

Each output directory must be new. The cluster uses PostgreSQL's defaults for
durability, memory and query limits, and lives only for the invocation.
`--data-dir` selects the filesystem for the disposable cluster, so a cloud
runner can use an attached volume for a larger sweep. The script uses loopback
and its own cluster even if the shell already has a database connection.

## Read the measurements

- **Snapshot read.** The raw-record projection and primary-key order come from
  [`PgStore::snapshot`](../../crates/seikika-store/src/pg.rs#L257). A repeatable-read
  transaction streams the entire result across the PostgreSQL connection with
  binary COPY. The run reports consecutive post-seed timings and actual bytes
  received. Seikika's Rust materialization and derivation add work on the served
  path.
- **Indexed point read.** Native `pgbench` picks a Service key uniformly and
  retrieves the full JSONB value over a persistent connection.
- **Durable JSONB rewrite.** Each transaction updates a single random Service
  row, toggles one stored field and commits. This exercises the real table,
  index, TOAST and WAL. The served ingest path adds input-version allocation,
  an advisory transaction lock and application work.
- **JSONB value size.** The optional native probe holds the width at 256 string
  fields and finds two adjacent field sizes where PostgreSQL accepts one object
  and rejects the other. This measures the JSONB representation for giant
  values. It applies independently of the row-count experiment.

Choose row tiers that fit the runner's storage, then widen the client sweep
until extra clients deliver little additional throughput while tail latency
rises. The tool records every chosen point and stops on operational errors.
Window duration and client counts govern sampling. The result has no latency
pass/fail threshold. The load generator and server share the runner during
these measurements. A generator on a separate machine can further distinguish
server throughput from shared CPU and local transport costs.

`results.json` records settings, migration hashes, resource limits, row counts,
storage and WAL counters, raw snapshot timings, transaction rates and p50, p95
and p99. Where cgroup CPU accounting is available, the result records CPU time
for the whole runner separately from pgbench's own CPU time. Each tier retains the native `pgbench` summary and transaction logs.
Versioned bulk fixture loading is timed separately from the measurements.
Use the same seed, schema, client counts and runner conditions when comparing
branches. The harness uses SQL-generated values with the served fixture's
width, types and sparsity. The value hashes and resulting bytes differ.

## Results

See the [Codex Cloud database run](../../docs/research-log/2026-12-08-postgresql-catalog-capacity.md)
and its [preserved evidence](evidence/2026-12-08/README.md).

## Tool references

- [PostgreSQL 16 pgbench](https://www.postgresql.org/docs/16/pgbench.html)
- [PostgreSQL 16 database limits](https://www.postgresql.org/docs/16/limits.html)
