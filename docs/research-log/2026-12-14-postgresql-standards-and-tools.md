---
date: 2026-12-14
commit: 797f23260cbe7b31b0f66e10e905fb09aea90178
---

# PostgreSQL standards and tools

**Pilot Squawk on new SQL and keep the existing migration machinery.** Spend
the first integration effort on testing the previous image against data written
by the candidate. Use PostgreSQL's own plans, client measurements and restore
tools to explain behavior. The [proposed scorecards and review procedure](../../.seikika/postgres/README.md)
are advisory. No finding below changes a released migration.

## What a DBA and query reviewer would challenge

| Observation in this checkout | Decision at risk and next evidence |
| --- | --- |
| [PgStore](../../crates/seikika-store/src/pg.rs) takes an advisory transaction lock and replays six scripts on startup. Its [contract](../../crates/seikika-store/schema-contract.yaml) declares no relations. [DX](../../crates/seikika-dx/contract/schema-contract.yaml) declares tables and views and uses a ledger. | A contract comparison can miss the meaning of arbitrary SQL. Compare fresh and upgraded catalogs and exercise startup under a blocker. Separate the right to migrate from ordinary DML where the deployment permits it. PgStore still needs startup DDL privileges. |
| [Migration 6](../../crates/seikika-store/migrations/0006_token_scope.sql) adds a nullable restriction without raising either floor. The client at `8c635169^` selected only the subject of an active token. | An older process could miss the restriction. Test an explicit denial on rollback before enabling issuance across versions. The historical query demonstrates a hazard. It does not establish which releases are currently supported or a bypass on a current deployment. |
| The [upgrade experiment](../../experiments/backstage-compare/upgrade.py) switches old → current → old and reads an entity. | Extend the transcript with new-format writes, an old writer and expected values and denials. Keep the zero manual step expectation. |
| The [capacity sweep](2026-12-08-postgresql-catalog-capacity.md) streamed 4.68 GB in 25.1–25.7 s at 524,288 wide rows. Point reads reached 44,365 TPS at four clients. Write throughput flattened as latency rose. | Track whole-snapshot bytes, client time and concurrent writes separately. Test pool and lease occupancy across replicas before increasing connections. |
| The [served experiment](2026-12-08-federated-catalog-capacity-on-postgresql.md) crossed a busy-query p95 budget at 1,536 rows. A separate publication hit a 16 MiB limit. | Follow the request through transfer, derivation and publication. Neither observation alone justifies a database refactor or another index. |

## Reproduction and limits

I used the source CLI at the revision above, a temporary Squawk install and
disposable PostgreSQL 16.11 clusters. The PostgreSQL license permits this local
use. The [Squawk wheel metadata](https://pypi.org/pypi/squawk-cli/2.75.0/json)
offers Apache-2.0 or MIT. I used the MIT option for local evaluation, with no
redistribution or hosted integration. The Linux x86-64 wheel SHA-256 was
`267ac78b8e05848338948dc0d73818d870cf2f43d86e802d422dad30f0642710`.
Recheck the pinned artifact, licenses and service terms before adopting or
redistributing any candidate. No customer data or database access was needed.

From the checkout root with the built tools on PATH, a fresh PGDIR, PGBIN
pointing to PostgreSQL 16 and a new output directory, the checks were

```sh
seikika contract check crates/seikika-store/schema-contract.yaml --against HEAD
seikika contract check crates/seikika-dx/contract/schema-contract.yaml --against HEAD
squawk --pg-version 16.0 --assume-in-transaction --reporter json \
  crates/seikika-store/migrations/*.sql crates/seikika-dx/contract/migrations/*.sql
bash scripts/m2-acceptance.sh
python3 -B experiments/federation-load/postgres_load.py \
  --tiers 1024 --fields 16 --clients 1,4 --seconds 2 --out /tmp/pg-smoke2
```

* Both unchanged contracts passed against HEAD at levels 6 and 1. This checks
  invocation only. A change review needs a genuine base and release references.
* Squawk 2.75.0 exited 1 with 14 JSON warnings over seven files. Five preferred
  bigint, one preferred identity, four requested lock timeouts and four requested
  statement timeouts. [The contract connector](../../crates/seikika-store/src/schema_contract/pg.rs)
  sets 30 s lock and 120 s statement limits on its connection. Squawk sees the
  SQL file in isolation. The startup pool acquisition deadline in PgStore does
  not bound a later lock wait. Verify effective settings on each path. Keep
  file, rule, location, tool version and disposition for new findings.
* M2 passed, including restart, four publication tests, seven live schema
  contract tests and action recovery across replicas. The small capacity smoke
  produced two snapshot samples and four pgbench windows. I built the
  [verified source archive](https://ftp.postgresql.org/pub/source/v16.11/)
  with optimization disabled. The short run verifies collection only.
* In a separate socket-only cluster I applied scripts 1–5, inserted a legacy
  token, held ACCESS SHARE on the token table and ran migration 6 in a transaction
  with a 100 ms local lock timeout. It timed out and left zero scope columns.
  After releasing the blocker I replayed all six scripts twice and added a
  scoped row. The historical lookup returned its subject without scope.
  A custom-format pg_dump and pg_restore into an empty database preserved
  the unscoped and scoped values. This SQL probe lacks an old application
  binary, representative traffic, role coverage and recovery clocks.
* On 10,000 generated raw records for one connector and kind after ANALYZE,
  EXPLAIN (ANALYZE, BUFFERS, WAL, TIMING OFF, FORMAT JSON) reported an index
  scan on raw_records_pkey for both equality on the three keys and an ordered
  full read. Actual rows were 1 and 10,000 respectively. This is why a score
  for “uses an index” would be misleading.
* The handbook, linked portal, eight scorecard assertions and synthetic receipt
  replay were exercised. A fresh reader failed cross-tenant output, unsafe
  interim visibility and excess data loss, and withheld approval for an
  incomplete load window and two catalogs without an independent target.
  The reader flagged ambiguity over partial visibility and a missed objective
  alongside missing evidence. Both contracts now make those failures explicit.
  The live report without receipts returned five unknowns. None of the trials
  above establishes full conformance.

## Tool choices

The remaining candidates were reviewed from upstream documentation. Only the
tools described in the reproduction section were run.

| Candidate | Local or CI use and evidence | Decision |
| --- | --- | --- |
| [Squawk](https://github.com/sbdchd/squawk) | Editor and changed-SQL CI. Preserve native JSON warnings and the transaction setting. | First lint pilot. Triage against execution context. Keep immutable history out of remediation. |
| [pg-schema-diff](https://github.com/stripe/pg-schema-diff) | Compare two disposable schemas and inspect proposed SQL and hazards. | Trial for drift or unexpected rewrites. Review supported objects. Never auto-apply its plan alongside startup replay. |
| [Atlas migration lint](https://atlasgo.io/versioned/lint) | Analyze migration history with a development database. The vendor lists this as a Pro feature. | Revisit if the pilot misses material cases and licensing, login and CI data handling are acceptable. |
| [pgTAP](https://pgtap.org/documentation.html) | SQL assertions with TAP output for keys, types, permissions and negative writes in isolated CI. | Prefer existing Rust tests first. Add only for uncovered database invariants where the extension is available. |
| [pg_stat_statements](https://www.postgresql.org/docs/16/pgstatstatements.html) and [pgBadger](https://github.com/darold/pgbadger) | Rank normalized query families by calls, total time and blocks, or analyze approved server logs. | Optional workload discovery. Preloading may require restart. Check privileges, reset windows and log privacy. Aggregated means cannot establish client p95. |
| [HypoPG](https://github.com/HypoPG/hypopg) | Compare planner choices with hypothetical indexes in a developer session. | Exploratory only. Plain EXPLAIN can see them. Build a real candidate in isolation to measure execution and write costs. |
| [EXPLAIN](https://www.postgresql.org/docs/16/sql-explain.html) and [pgbench](https://www.postgresql.org/docs/16/pgbench.html) | Preserve JSON plans, per-transaction logs, errors and actual client throughput. | First measurement choice. Reuse the [existing harness](../../experiments/federation-load/POSTGRES.md) and add application-path samples. |
| [pg_dump and pg_restore](https://www.postgresql.org/docs/16/backup-dump.html) | Compare the restored state with a trusted application checkpoint. | Use for logical restore rehearsals. Separately exercise the deployed backup and point-in-time recovery service. |

## PostgreSQL 16 references

* [ALTER TABLE locking and validation](https://www.postgresql.org/docs/16/sql-altertable.html),
  [transaction and advisory locks](https://www.postgresql.org/docs/16/explicit-locking.html),
  [session timeouts](https://www.postgresql.org/docs/16/runtime-config-client.html)
* [Constraint semantics](https://www.postgresql.org/docs/16/ddl-constraints.html),
  [concurrent index caveats](https://www.postgresql.org/docs/16/sql-createindex.html),
  [multicolumn indexes](https://www.postgresql.org/docs/16/indexes-multicolumn.html)
* [Reading plans](https://www.postgresql.org/docs/16/using-explain.html),
  [statistics, vacuum and transaction age](https://www.postgresql.org/docs/16/routine-vacuuming.html)
