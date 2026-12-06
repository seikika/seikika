# durable-schema

**Status: archived, rejected option ([D01M938EYJJEDCA61SXAB3YS1F7](../../docs/decisions/D01M938EYJJEDCA61SXAB3YS1F7.md)).** Durable workflows are out
of core Seikika, so there is no `Durable` contract and this schema is not used. Seikika records action
runs in `seikika.runs` under a per-run lease and leaves durable execution to executors
([v1-spec.md](../../docs/v1-spec.md) §8.1). The files are kept as the record of the option the
decision rejected; the result below still holds for the question it asked.

**Question** (Q4 and D39, both since closed): can v1's `Durable` contract run on a
minimal Postgres schema that is a **column subset of DBOS's system tables**, so that adopting the DBOS
Rust SDK later is a migration rather than a redesign?

**Answer (2026-11-20, Postgres 16.15): yes for the behaviours v1 needs.** [`schema.sql`](./schema.sql)
uses DBOS's table and column names (`workflow_status`, `operation_outputs`, `notifications`, from
`dbos-transact-rust` at `bad825f`, `migrations/1_initial_dbos_schema.sql`) plus one Seikika table
(`executors`, for instance heartbeats). [`test.sql`](./test.sql) shows:

| Behaviour | Result |
|---|---|
| A second workflow with the same idempotency key (`deduplication_id`) | Rejected (unique violation) |
| Replaying a completed step | Returns the stored output; nothing re-runs |
| Instance A dies (stale heartbeat) with a `PENDING` workflow | Instance B claims it, `recovery_attempts` = 1 |
| An approval delivered as a notification | Consumed exactly once (`FOR UPDATE SKIP LOCKED`) |

Not shown: the Rust `Durable` implementation, timers (`workflow_deadline_epoch_ms`), or a crash
*inside* a step (the step's external call must carry the run's idempotency key, P12).

Run: `./run.sh` (needs Postgres 16 binaries).
