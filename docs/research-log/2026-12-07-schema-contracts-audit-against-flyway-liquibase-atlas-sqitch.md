---
date: 2026-12-07
---

# Schema contracts audit against Flyway, Liquibase, Atlas, Sqitch and others

**Result: `seikika contract` holds under concurrent migration and rolls back a failing
migration, but five defects reproduce.** A migration file with its own `COMMIT` breaks
all-or-nothing, reserved words pass `check` and break `migrate`, `verify` depends on the
connection's `search_path`, the guard grows by one statement per migration, and credential
redaction misses percent-encoded user names. The comparison with seven migration tools and two
expand/contract tools is in [schema-contracts.md §7](../design/schema-contracts.md#7-how-this-compares-to-other-shared-schema-contract-systems).
This is maintainer-layer work on the box; no code changed here.

## Setup

| Item | Value |
|---|---|
| Binary | `target/debug/seikika`, the shared debug build in the main checkout; the worktree was at `1d021d1` |
| Database | A throwaway Postgres 16.15 cluster on a local socket, removed afterwards |
| Contracts | Hand-written `schema-contract.yaml` files with numbered `.sql` migrations, one directory per repro |
| Comparison sources | Blobless `git clone` of each tool's GitHub repository at the commits under *Sources read* |

## Repros

| # | What was run | Observed | Expected |
|---|---|---|---|
| 1 | Migration 1 is `BEGIN; CREATE TABLE custom.t_one (a int); COMMIT;` (Sqitch's own deploy template shape); migration 2 is `SELECT 1/0;`. `seikika contract migrate` on an empty store | Exit 2 with `migration 2 … division by zero`; afterwards `custom.t_one` exists and the ledger holds row 1 | Nothing applied, ledger empty |
| 1b | The same files without `BEGIN`/`COMMIT` | Fails; no table and no ledger rows | Same: rollback works |
| 2 | `schema: user` | `contract check` exits 0; `migrate` fails with `syntax error at or near "user"` from the ledger DDL | `check` refuses the name |
| 3 | A column whose type is a domain in schema `custom`; `verify` as a role whose `search_path` includes `custom`, then as one whose path does not | `format_type` prints `email` in the first case and `custom.email` in the second, so a declared type matches for one role and not the other | Same result whatever the role's `search_path` |
| 4 | Contracts with 6, 100 and 1000 trivial migrations; `contract guard --as writer` piped into a loop of 200 `BEGIN; <guard>; COMMIT;` transactions | Table below | Roughly constant cost |
| 5a | URL `postgres://us%40er:pw@…` with a role that does not exist | Error names `role "us@er"` in clear | The user name redacted |
| 5b | User name `bob`, password in `?password=` | Message read `role "***"`; no error happened to quote the query password | Redacted, and only exact components |
| 5c | Short or common user name (from reading `redact`, not run) | A plain substring replace masks the string wherever it appears in the message | Only the user name itself is masked |
| 6 | Four `migrate` processes started together on a fresh store | One `applied 1`, three `nothing to apply`, one ledger row | Same |
| 7 | 1000 migrations: `check`, first `migrate`, second `migrate`, `verify` | 0.06 s, 0.35 s, 0.11 s, 0.10 s | No step grows out of proportion |

Two redaction inputs behaved: a value that is not a URL but contains the password gave a generic
`relative URL` parse error, and a bad `sslmode` value did not echo the URL.

### Guard cost per transaction

Mean wall time over 200 transactions, `BEGIN; <guard>; COMMIT;`, local socket. The one-query
variant was hand-written for the comparison: it joins the ledger to a `VALUES` list of
`(id, sha256)` and returns the first missing or drifted id, so the error messages stay the same.

| Migrations in the contract | Current guard (one `SELECT` per migration) | One query against a `VALUES` list |
|---|---|---|
| Baseline, `SELECT 1` | 0.32 ms | n/a |
| 6 | 1.12 ms | 1.25 ms |
| 100 | 5.49 ms | 1.46 ms |
| 1000 | 41.8 ms | 4.37 ms |

The current guard for 1000 migrations is 280 KB of SQL.

## Where each defect lives

| # | Code | Cause |
|---|---|---|
| 1 | `crates/seikika-store/src/schema_contract/pg.rs`, the apply loop in `migrate` | Each file goes to `sqlx::raw_sql` as one multi-statement query inside the transaction, so a `COMMIT` in the file ends it and releases the advisory lock; `check` does not look for transaction control |
| 2 | `identifier()` in `crates/seikika-store/src/schema_contract.rs` | Accepts any lowercase name up to 63 bytes; names are interpolated unquoted by `ledger_ddl`, the ledger `INSERT` and `guard` |
| 3 | `verify` in `pg.rs` | Compares declared types with `format_type`, whose output depends on `search_path`, and never sets it |
| 4 | `guard` in `pg.rs` | One `SELECT (CASE …)` per migration |
| 5 | `redact` in `crates/seikika-cli/src/contract.rs` | Replaces the raw URL substrings; does not percent-decode, and replaces substrings rather than components |

## Sources read

| Tool | Repository | Commit | What was read |
|---|---|---|---|
| Flyway | flyway/flyway | `106acda188f75d033976f0eb41025de376667122` | `ChecksumCalculator.java`, `PostgreSQLAdvisoryLockTemplate.java`, `PostgreSQLParser.java` |
| Liquibase | liquibase/liquibase | `2acb679006aca01152d69ffa8f627f33ce585d69` | `CheckSum.java`, `StringUtil.java`, `LockService.java`, `PostgreSQLSessionLockService.java` |
| Atlas | ariga/atlas | `ebac23a152204aef7b769e7239a27e4fb53e9026` | `sql/migrate/dir.go`, `sql/sqlcheck/{destructive,incompatible,datadepend}`, `cmd/atlas/internal/cmdapi/migrate.go`, `skills/atlas/references/drift.md` |
| Sqitch | sqitchers/sqitch | `b08e5c8a773ee4ab5ea4ab7cf6f7a16c55d6994e` | `lib/App/Sqitch/Engine/pg.pm`, `etc/templates/deploy/pg.tmpl` |
| Alembic | sqlalchemy/alembic | `c18f7eb2bd34719f358cc9e1e243b28338a52adf` | `alembic/runtime/migration.py`, `alembic/command.py` |
| Django | django/django | `6016ff95f8e67cea25dd3161aeb895bc5eab19d7` | `django/db/migrations/recorder.py`, `executor.py`, `core/management/commands/migrate.py` |
| Rails | rails/rails | `7cd7f9f905e8cacca85f48db02540555c67b2144` | `activerecord/lib/active_record/migration.rb` |
| pgroll | xataio/pgroll | `448b29ba2215da4619d2eb8ee543957c6acfa95a` | `README.md`, `pkg/state/init.sql`, `pkg/roll/execute.go` |
| Reshape | fabianlindfors/reshape | `1c52737b3213bede6997815d4b1f59c6b9174eba` | `README.md`, `src/db.rs` |
| Confluent Schema Registry | confluentinc/schema-registry | `872e905e95f436901f15ca46da3c54b1da5f6a6f` | `client/…/CompatibilityLevel.java` |

## Reachability

| Route | Result |
|---|---|
| `git clone --filter=blob:none` of every repository above | Worked |
| `gh api` against `flyway/flyway` | Refused with HTTP 403 by the proxy; the clone was used instead |
| Vendor documentation sites (atlasgo.io, documentation.red-gate.com, docs.liquibase.com) | Not used; Atlas's behavior came from the reference pages in its repository |

## Friction

The disk filled to 100% mid-audit; `target/debug/deps` held about 40 GB and an old
`target/coverage` 3.6 GB. Deleting the coverage cache was refused by the session's permission
system, and space came back by other means.
