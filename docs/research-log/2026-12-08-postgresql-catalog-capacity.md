---
date: 2026-12-08
commit: 3ffa8f36c50d2793c4d2b5692f67606eaf7f29ce
---

# PostgreSQL catalog capacity

PostgreSQL completed the sweep through **524,288 Service records and 256 extra
fields per record**. The largest ordered snapshot streamed **4.68 GB in
25.1–25.7 seconds**. Indexed point reads at that tier reached **44,365 TPS with
four clients**. At 32 clients they fell to 41,752 TPS, and p95 rose from
0.146 to 1.157 ms. Durable JSONB rewrites went from 7,493 to 7,647 TPS
when going from 16 to 32 clients, while p95 doubled from 3.829 to 7.666 ms.

| Service rows | Snapshot output | Snapshot times | Indexed read TPS, 4 / 32 clients | Durable rewrite TPS, 16 / 32 clients |
| ---: | ---: | ---: | ---: | ---: |
| 16,384 | 0.146 GB | 0.75–0.82 s | 42,282 / 47,145 | 6,702 / 7,915 |
| 65,536 | 0.585 GB | 3.31–3.53 s | 38,415 / 40,038 | 8,164 / 8,946 |
| 262,144 | 2.341 GB | 13.34–15.80 s | 42,868 / 36,652 | 8,389 / 9,106 |
| 524,288 | 4.682 GB | 25.14–25.71 s | 44,365 / 41,752 | 7,493 / 7,647 |

The largest raw-record relation occupied 3.80 GiB before the load windows and
3.92 GiB afterward. Those windows generated 2.72 GiB of WAL. PostgreSQL logged
frequent checkpoints in the write-heavy portions of the sweep. The stock
configuration's write tail includes that maintenance work.

The snapshot uses the full ordered raw-record query, which transmits every
stored record. The fast point-read results use the existing primary key.
The earlier [federated grid experiment](2026-12-08-federated-catalog-capacity-on-postgresql.md)
observed a 16 MiB per-source publication boundary. This run shows the
database can read a much larger catalog before that publication machinery runs.

## Conditions

The load generator and PostgreSQL 16.16 shared the Codex Cloud runner's four-vCPU
quota and 16 GiB memory limit. The new database applied all five Seikika
migrations. PostgreSQL selected 128 MiB shared buffers, 4 MiB work memory, 100
connections and 1 GiB maximum WAL size. Synchronous commits, fsync, full-page
writes and autovacuum were enabled.

The workload reused the catalog fixture's Service field types and sparsity,
with 256 extra fields and SQL-generated values. It measured the complete
ordered raw-record snapshot over a database connection, as well as prepared
point reads and durable rewrites of one JSONB field using pgbench. Each
pgbench window ran for six seconds. The tiers grew in one cluster, so later
measurements include the effects of earlier writes and routine maintenance.
The SQL uses Seikika's physical schema. Application connection pools, ingest
serialization and derivation sit outside these measurements.

See the [runbook and exact reproduction commands](../../experiments/federation-load/POSTGRES.md).

## Higher concurrency and the native JSONB boundary

A fresh 65,536-row run extended the client sweep to 96 while keeping the same
field width and durability settings. Both statement and lock timeouts were
disabled, and PostgreSQL reported no temporary-file limit.

| Workload | Clients | TPS | p95 | Runner CPU cores used | pgbench CPU cores used |
| --- | ---: | ---: | ---: | ---: | ---: |
| Indexed read | 32 | 37,638 | 1.32 ms | 4.00 | 0.54 |
| Indexed read | 64 | 38,486 | 2.74 ms | 3.99 | 0.49 |
| Indexed read | 96 | 39,188 | 5.45 ms | 3.99 | 0.46 |
| Durable rewrite | 32 | 7,248 | 8.77 ms | 3.26 | 0.15 |
| Durable rewrite | 64 | 7,037 | 24.73 ms | 3.57 | 0.15 |
| Durable rewrite | 96 | 7,561 | 34.75 ms | 3.85 | 0.16 |

Tripling the clients raised throughput by about 4% for each workload and
roughly quadrupled p95. The read windows consumed the runner's CPU quota.
The separate pgbench CPU measurements show how much of that time the generator
used. These are host-level workload ceilings under the measured conditions.

The same cluster also constructed a single JSONB object with 256 string fields.
It accepted **1,048,558 bytes per field**, yielding a 268,435,208-byte object.
At **1,048,559 bytes per field**, PostgreSQL returned SQLSTATE `54000` and
reported an object-elements maximum of **268,435,455 bytes**. This is a native
format boundary for one very large value. The row sweep used many smaller JSONB
values and completed its largest tier.

```sh
python3 experiments/federation-load/postgres_load.py --tiers 65536 \
  --clients 32,64,96 --seconds 6 --snapshot-runs 1 --jsonb-boundary \
  --out /tmp/seikika-postgres-boundaries
```

## Verification

The disposable cluster pilot, the four row tiers, the 96-client replay, and
both sides of PostgreSQL's JSONB boundary ran on Codex Cloud. Native pgbench
counts were checked against transaction logs on the concurrency replay. Ruff,
Python compilation, research-log validation and the Git diff whitespace check passed.
