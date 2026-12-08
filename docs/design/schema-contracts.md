# Schema Contracts: A Shared Database Is an Integration Channel

*Status: built ([D01M98P6QTXK4Z61E1A9GH8GBEB](../decisions/D01M98P6QTXK4Z61E1A9GH8GBEB.md)) in
`crates/seikika-store/src/schema_contract.rs` and `seikika contract`, for Postgres. This document
is about the box: how Seikika keeps a database that several clients share trustworthy while each
evolves. It adds no tool. An audit against other migration tools found five defects, fixed by
[D01M98ZXP15QKYMVQ88JPTFXWHV](../decisions/D01M98ZXP15QKYMVQ88JPTFXWHV.md) (§7.4).*

## 1. Conclusion

When clients of different versions read and write one database, the database is their
communication channel, and its schema is their contract. Seikika states that contract in a file
and checks it at three moments:

| Moment | Check | Command |
|---|---|---|
| Before merge | The file is well formed, applied migrations are unchanged, and every breaking change raises a level | `seikika contract check FILE --against BASE` (CI: `mise run check:schema-contracts`) |
| Before use | The database's ledger matches the file, admits this client's level, and has every declared column with its type | `seikika contract migrate` / `verify` |
| In every transaction | The ledger still admits this client, and no migration runs underneath it | `seikika contract guard` (SQL the client runs first) |

## 2. The contract file

```yaml
contract: seikika-dx           # the ledger key; never renamed
schema: custom                 # where relations and the ledger live
ledger: seikika_dx_migrations
migrations:                    # append-only; ids count up from 1
  - {id: 1, file: migrations/0001_v1.sql, description: v1 publications and views, minWriter: 1, minReader: 1}
relations:                     # what clients rely on, as format_type prints it
  seikika_publication: {kind: table, columns: [publisher text, portal text, report bytea]}
  seikika_v1_publications: {kind: view, columns: [publisher text, portal text, current boolean]}
```

A client's **level** is the id of the newest migration in the file it ships with. Each migration
states the oldest writer level and the oldest reader level the store still serves once it is
applied, the way a schema registry states a subject's compatibility.

| Change | Breaks | The new migration's levels |
|---|---|---|
| Add a table, a view, or a column | Nobody: tolerant readers ignore what they do not know | Unchanged |
| Remove or retype a table column, or remove a table | Writers built before it | `minWriter` = its own id |
| Remove or retype a view column, or remove a view | Readers built before it | `minReader` = its own id. Better: add `…_v2_…` views beside the v1 ones and retire v1 later |
| Edit an applied migration | Every store that applied it | Never; add a migration |

Tables are the writers' surface and views the readers'. A reader that queries a table directly has
no contract.

## 3. The ledger and the guard

`migrate` takes the contract's advisory lock exclusively and creates the ledger only if it is
missing, so a store that is up to date needs no CREATE privilege. It refuses on drift (an applied
migration whose checksum differs) or a gap, applies the missing migrations with their ledger rows
in one transaction, and verifies the result. A store already ahead of the
file is left alone while its migrations still admit the client's level.

`guard` prints SQL that takes the same lock shared and asserts, without procedural code, that the
ledger exists, that it has this file's migrations with their checksums, and that no applied
migration's level for this role is above the client's. A failure is an error whose message starts `seikika-contract:`.
A client runs it first in each transaction, so a migration cannot change the schema between the
check and the write.

## 4. Seikika's own schema

`crates/seikika-store/schema-contract.yaml` declares `PgStore`'s migrations, and CI checks it like
any other. `PgStore` re-runs those files at start-up, each idempotent, and does not keep the
ledger yet. Until it does, the check that matters for it is the one before merge.

## 5. Portability

| Guarantee | Postgres | Others |
|---|---|---|
| Ledger, checksums, levels, CI check | Yes | Yes: they are in the file and the client |
| Views refuse to lose a column a dependent view uses | Yes | MySQL: no. Snowflake: the view becomes invalid. BigQuery: not enforced |
| Advisory locks for the guard and migrations | Yes | Snowflake and BigQuery: none; a lock table would stand in |
| Transactional DDL | Yes | MySQL: no. Snowflake: DDL commits |
| Enforced keys and constraints | Yes | Snowflake and BigQuery do not enforce them |

Only Postgres is implemented, and the database-enforced guarantees hold only there.

## 6. Limits

- **Readers outside the contract.** SQL written by people, such as a DX scorecard's query, reads
  the views but ships with no level. Removing a v1 view breaks it silently. The DX example's README
  marks its SQL blocks and its acceptance runs them; other consumers need their own.
- **Who migrates.** Any writer at a newer level may apply migrations. At scale, one party should
  own migrations and every other client only `verify`.
- **No usage record.** Nothing records which readers still use v1 views, so retiring them is a
  judgement.

## 7. How this compares to other shared-schema contract systems

### 7.1 Conclusions

1. **Seikika is the only system compared here that checks the client as well as the migrator.**
   Migration tools (Flyway, Liquibase, Atlas, Sqitch, Alembic, Django, Rails) lock out a second
   migrator and check their own history. None lets a running client assert, inside each of its
   transactions, that the store still admits its version. The guard does, and its shared lock keeps
   a migration from running underneath a guarded write.
2. **pgroll and Reshape are the closest rivals for clients of several versions, and they solve a
   different problem.** They keep two schema versions live as generated views, translate writes
   between them with triggers, and let each client choose its version with `search_path`. Seikika
   translates nothing: each migration states the oldest writer and reader it still serves, and
   older clients are refused. The two could compose, with a pgroll version schema as a contract's
   read surface.
3. **Atlas detects breaking changes; Seikika declares them.** Atlas lint analyzes the SQL and
   reports destructive (DS101–DS103), backward-incompatible (BC101–BC102) and data-dependent
   (MF101–MF104) changes. Seikika compares the declared `relations` with the base revision's and
   requires a raised level, and `verify` proves the declaration matches the database. Atlas lint
   beside `contract check` would be a tool in the box, not a replacement for either.
4. **Transaction handling is where Seikika trails.** Flyway detects `CREATE INDEX CONCURRENTLY`
   and runs it outside a transaction; Atlas, Liquibase, Alembic, Django and Rails let a file or
   migration opt out. Seikika runs every pending migration in one transaction, with no opt-out:
   `check` refuses a file that controls the transaction or needs to run outside one, and
   `migrate` stops when a file ended its transaction anyway (§7.4, defect 1).
5. **Keep raw-byte checksums, and have `check` refuse carriage returns and byte order marks in
   migration files** (§7.3), as
   [D01M98ZXP15QKYMVQ88JPTFXWHV](../decisions/D01M98ZXP15QKYMVQ88JPTFXWHV.md) decides.

The audit behind this section, with its repros, timings and the source commits read, is the
[research-log entry of 2026-12-07](../research-log/2026-12-07-schema-contracts-audit-against-flyway-liquibase-atlas-sqitch.md).

### 7.2 Comparison

Each cell was read from the tool's source at the commits under *Sources*, except where it says
otherwise. "Not checked" means the source was not read on that point.

| Concern | Seikika `contract` | Flyway | Liquibase | Atlas | Sqitch | Alembic, Django, Rails | pgroll, Reshape |
|---|---|---|---|---|---|---|---|
| Migration checksum | SHA-256 of the file's raw bytes, per migration, in the ledger | CRC32 over lines: line endings dropped, BOM filtered | MD5 after standardizing line endings and NFC normalization, tagged with a checksum version | SHA-256 of raw bytes, chained over file names and contents, in `atlas.sum` beside the files | SHA-1 `script_hash` of the deploy script | None. Alembic keeps one `version_num`; Django app, name and time applied; Rails the version | pgroll stores each migration's JSON; Reshape not checked |
| An applied migration edited | `check --against` fails before merge; `migrate`, `verify` and the guard refuse | `validate` fails (documentation) | Update fails (documentation) | `ErrChecksumMismatch` when `atlas.sum` does not match the files | Not checked | Nothing detects it | Not checked |
| Lock against a second migrator | `pg_advisory_xact_lock` on the contract's key, exclusive | `pg_try_advisory_xact_lock`, or the session form | `DATABASECHANGELOGLOCK` table; a session advisory lock on Postgres | `Driver.Lock("atlas_migrate_execute")`; `migrate drift` takes the same lock | `LOCK TABLE changes IN EXCLUSIVE MODE` and `pg_advisory_lock(75474063)` | Rails: advisory lock, `ConcurrentMigrationError`. Alembic, Django: none found | pgroll: a unique index allows one active migration per schema. Reshape: advisory lock |
| Lock against running clients | The guard takes the same key, shared, in every client transaction | None | None | None | None | None | Not needed: old and new views stay valid together |
| Transaction scope | All pending migrations and their ledger rows in one transaction | One per migration | Per changeset; `runInTransaction` opts out | Per file or per run; `-- atlas:txmode none` opts out | The script's own `BEGIN`/`COMMIT` | Alembic `transaction_per_migration` and `autocommit_block`; Django `Migration.atomic`; Rails `disable_ddl_transaction!` | Phased: start, then complete or roll back |
| Non-transactional statements | Not detected (defect 1) | `CREATE`/`DROP INDEX CONCURRENTLY` detected and run outside a transaction | Declared by the author | Declared by the author | Left to the author | Declared by the author | Not checked |
| Breaking-change detection | Declared: a changed table or view column must raise `minWriter` or `minReader`, checked against the base revision | None | None | Lint DS101–DS103, BC101–BC102, MF101–MF104 | None | None found | Each operation is expand/contract by construction |
| Drift between file and database | Ledger checksums on `migrate`, `verify` and every guard; declared columns and types on `verify` | `validate` | Checksums on update | `migrate drift` (needs `atlas login`) diffs the live schema; a pre-apply drift check | User-written `verify` scripts | Pending migrations only: Django `migrate --check`, Rails `PendingMigrationError` | Not checked |
| Clients of several versions | Ledger levels admit a range; the guard refuses a writer below `minWriter` or a reader below `minReader` | One version | One version | One version | One version | One version; Rails refuses to serve with pending migrations | Two versions live, writes translated by triggers |
| Read interface | Views are the readers' surface; `_v2_` views beside `_v1_`; `verify` checks their columns | None | None | None | None | None | A generated view schema per version, chosen with `search_path` |

The level model is the schema registry's, moved to SQL. Confluent Schema Registry's levels are
`BACKWARD`, `FORWARD` and `FULL`, each with a `_TRANSITIVE` form. `minReader` and `minWriter` are
transitive floors: a client is checked against every applied migration, not only the newest.

### 7.3 Checksums and CRLF: decided

Hash the raw bytes, as Seikika, Atlas and Sqitch do, and make `contract check` refuse a migration
file that contains a carriage return or starts with a UTF-8 byte order mark. Repositories that
ship contracts add `*.sql text eol=lf` to `.gitattributes`.

| Option | A checkout that turned LF into CRLF | Cost |
|---|---|---|
| Raw bytes, no check (today) | Every migration reads as drifted at `migrate`, against the live store | A refusal far from its cause |
| Normalize, as Flyway and Liquibase do | Passes | Changing the rule later needs a checksum version and re-hashing every ledger, as Liquibase carries; the hash no longer names the bytes Postgres ran |
| Raw bytes, and `check` refuses CR and BOM (decided) | `check` fails before merge, naming the file | One more `check` problem; existing ledgers stay valid |

### 7.4 Defects found by the audit

All five reproduced against the build audited. Each is fixed, with the tests §8 names
([D01M98ZXP15QKYMVQ88JPTFXWHV](../decisions/D01M98ZXP15QKYMVQ88JPTFXWHV.md)).

| # | Defect | Effect | Fix |
|---|---|---|---|
| 1 | A migration file containing `BEGIN`/`COMMIT`, as Sqitch's deploy template does, commits partway | Migration 1 stayed applied with its ledger row after migration 2 failed, and the advisory lock was released early | `check` refuses transaction control and `CONCURRENTLY`; `migrate` asserts after each file, before its ledger row, that the transaction is unchanged (`pg_current_xact_id()`) |
| 2 | `identifier()` accepts reserved words, and names are interpolated unquoted | `schema: user` passes `check` and fails `migrate` with a syntax error | `check` refuses Postgres reserved words as names |
| 3 | `verify` compares `format_type` output, which depends on `search_path` | A domain or enum in the contract's schema prints unqualified when that schema is on the role's path, so `verify` passes or fails by role setting | `verify` pins `search_path` (`SET LOCAL search_path = pg_catalog`) |
| 4 | The guard is one `SELECT` per migration | 41.8 ms and 280 KB of SQL per transaction at 1000 migrations | One query: the ledger joined to a `VALUES` list of `(id, sha256)`, returning the first missing or drifted id so the messages are unchanged (4.37 ms at 1000 in the audit) |
| 5 | Redaction replaces the URL's raw substrings | A percent-encoded user name (`us%40er`) appears decoded (`us@er`); a short user name masks unrelated text | Parse the URL, percent-decode its user name and password (and a `password` query parameter), and replace those exact values only |

## 8. Verification catalogue

Every property an agent should be able to re-check, with the check that decides it. "Proposed"
means no check exists yet. Unit tests run under `mise run test:rust`; the Postgres tests in
`crates/seikika-store/tests/schema_contract_pg.rs` run in `scripts/m2-acceptance.sh`; the store's are in
[schema_contract/tests.rs](../../crates/seikika-store/src/schema_contract/tests.rs) and the
CLI's in [tests/schema_contract.rs](../../crates/seikika-cli/tests/schema_contract.rs).
Acceptance cases are quoted from
[examples/dx-federation/acceptance.py](../../examples/dx-federation/acceptance.py)
(`mise run acceptance:dx`, Postgres 16).

| Kind | Property | Check | Expected |
|---|---|---|---|
| Correctness | A bad contract file reports every problem, not the first | `reports_every_problem_in_a_bad_contract` | Every problem code listed |
| Correctness | Each migration's checksum is the SHA-256 of its file | `loads_and_checksums_each_migration` | Matches |
| Correctness | An unchanged or additive contract passes against its base | `additive_change_is_compatible`; CLI `an_unchanged_or_additive_contract_passes` | Exit 0 |
| Correctness | Editing an applied migration fails before merge | `editing_an_applied_migration_is_refused`; CLI `editing_an_applied_migration_fails_with_exit_1` | Exit 1 |
| Correctness | Removing a migration or renaming the contract fails | `removing_a_migration_or_renaming_the_contract_is_refused` | Refused |
| Correctness | Dropping or retyping a view column needs a higher `minReader` | `breaking_a_view_needs_a_higher_reader_level`; CLI `dropping_a_view_column_without_raising_min_reader_fails` | Exit 1 |
| Correctness | Retyping a table column needs a higher `minWriter` | `retyping_a_table_column_needs_a_higher_writer_level` | Refused |
| Correctness | Declared relations change only with a migration | `relations_change_only_with_a_migration` | Refused |
| Correctness | An unknown base revision is a usage error | CLI `an_unknown_revision_fails_with_exit_2` | Exit 2 |
| Correctness | A moved contract is checked against the base's file of the same `contract:` name, so a move cannot hide an edited migration | CLI `a_moved_contract_is_checked_against_its_old_path`, `a_contract_under_a_new_name_is_new` | Exit 1 for the edit; `moved from …` |
| Correctness | Two files at the base declaring one contract are a usage error | CLI `two_files_declaring_one_contract_at_the_base_fail_with_exit_2` | Exit 2 |
| Correctness | Every committed contract is compatible with the merge base | `mise run check:schema-contracts BASE`, in CI | Exit 0 |
| Correctness | `PgStore`'s own migrations form a valid contract | `the_store_declares_its_own_migrations_as_a_contract` | Passes |
| Correctness | A drifted checksum or a gap in the ledger is refused | `drift_and_gaps_in_the_ledger_are_refused`; acceptance "an edited ledger checksum is refused" | Refused |
| Correctness | The guard checks every known migration, and names the first problem: a missing ledger, fewer migrations, drift, a newer level | `guard_sql_quotes_and_checks_every_known_migration`; `the_guard_names_the_first_problem_in_one_query` in [schema_contract_pg.rs](../../crates/seikika-store/tests/schema_contract_pg.rs) | Each message as before the fix |
| Correctness | Older clients keep working until a migration raises their floor | `a_store_admits_older_clients_until_a_migration_raises_their_floor`; acceptance "a newer client applies an additive migration 2; the old client still writes and reads" and "a migration 3 with minWriter 3 refuses the old client's publish, not its reads" | Admitted, then refused as a writer only |
| Correctness | `verify` refuses a column changed behind the contract | Acceptance "a view column retyped behind the contract makes verify refuse" | Refused |
| Correctness | A reader role cannot migrate | Acceptance "before the first publish, read finds nothing and the read user cannot migrate" | Refused |
| Correctness | A failing migration leaves nothing applied | `a_failing_migration_leaves_nothing_applied` in [schema_contract_pg.rs](../../crates/seikika-store/tests/schema_contract_pg.rs) | No relation and no ledger row |
| Correctness | A file with transaction control or `CONCURRENTLY` is refused (defect 1) | `refuses_a_migration_that_controls_the_transaction`; the lexer's cases in [sql.rs](../../crates/seikika-store/src/schema_contract/sql.rs) (comments, strings, dollar quotes and `BEGIN ATOMIC` bodies are not statements) | `check` exits 1, naming the file |
| Correctness | `migrate` notices a transaction that ended inside a file (defect 1) | `a_migration_that_commits_is_caught_and_writes_no_ledger_row` in [schema_contract_pg.rs](../../crates/seikika-store/tests/schema_contract_pg.rs) | An error before that file's ledger row; no later migration applied |
| Correctness | Reserved words are refused as names (defect 2) | `refuses_reserved_words_that_would_need_quoting`; `the_reserved_list_is_sorted_for_binary_search` | `schema: user` fails `check` |
| Correctness | `verify` gives one result whatever the role's `search_path` (defect 3) | `verify_prints_types_the_same_whatever_the_search_path` in [schema_contract_pg.rs](../../crates/seikika-store/tests/schema_contract_pg.rs) (fails without the fix: `person.email is email, not path_audit.email`) | The same result both ways |
| Correctness | Errors never print the URL's user name or password (defect 5) | `redacts_the_user_and_password` in [contract.rs](../../crates/seikika-cli/src/contract.rs); acceptance "a wrong password fails without naming the host, user or password"; `redacts_decoded_names_and_query_credentials_but_not_parts_of_words` (a percent-encoded user name, `?user=` and `?password=`, a short user name) | Only the exact values replaced by `***` |
| Correctness | A migration file with a CR or a BOM is refused (§7.3, adopted) | `refuses_carriage_returns_and_byte_order_marks` | `check` exits 1, naming the file |
| Correctness | SQL written for people, with no level, still runs against the views | Acceptance "README: the level check gives PASS, WARN and FAIL as DX expects" and the other README cases | Output as printed in the README |
| Stability | Concurrent `migrate` runs apply each migration once | `concurrent_migrations_apply_each_migration_once` in [schema_contract_pg.rs](../../crates/seikika-store/tests/schema_contract_pg.rs) (four at once) | One `applied`, the rest `nothing to apply`; one ledger row per migration |
| Stability | No migration runs under a guarded transaction | `a_migration_waits_for_guarded_transactions` in [schema_contract_pg.rs](../../crates/seikika-store/tests/schema_contract_pg.rs) | `migrate` waits until the guarded transaction ends |
| Stability | Concurrent guarded writers all succeed | Acceptance "8 concurrent publishes all succeed and the newest run is current" | All succeed |
| Performance | Guard cost per transaction stays near flat as migrations accumulate (defect 4) | `the_guard_stays_fast_with_a_thousand_migrations` in [schema_contract_pg.rs](../../crates/seikika-store/tests/schema_contract_pg.rs); asserts under 30 ms so a shared CI runner passes | Under 10 ms mean at 1000 migrations on a local socket (audit: 41.8 ms before; 4.9 ms after the fix) |
| Performance | `check`, `migrate` and `verify` handle 1000 migrations | The same test, which asserts under 2 s each | Each under 1 s on a local socket (after the fix: 0.38 s first `migrate`, 0.02 s re-run, 0.01 s `verify`) |

## Sources

- Martin Fowler, IntegrationDatabase (bliki), on a shared database as integration (secondary).
- Confluent Schema Registry, `confluentinc/schema-registry` at `872e905`:
  `client/src/main/java/io/confluent/kafka/schemaregistry/CompatibilityLevel.java` (primary).
- Flyway, `flyway/flyway` at `106acda`: `ChecksumCalculator.java`,
  `PostgreSQLAdvisoryLockTemplate.java`, `PostgreSQLParser.java` (primary). What `validate`
  reports is from Flyway's documentation (secondary, from training knowledge).
- Liquibase, `liquibase/liquibase` at `2acb679`: `CheckSum.java`, `StringUtil.java`,
  `LockService.java`, `PostgreSQLSessionLockService.java`, `ChangeSet.java` (primary). That an
  update fails on a checksum mismatch is from its documentation (secondary, from training
  knowledge).
- Atlas, `ariga/atlas` at `ebac23a`: `sql/migrate/dir.go` (`NewHashFile`, `ErrChecksumMismatch`,
  the `txmode` directive), `sql/sqlcheck/destructive`, `sql/sqlcheck/incompatible`,
  `sql/sqlcheck/datadepend`, `cmd/atlas/internal/cmdapi/migrate.go`; `migrate drift` from
  `skills/atlas/references/drift.md` in the same repository (primary, the vendor's own reference).
- Sqitch, `sqitchers/sqitch` at `b08e5c8`: `lib/App/Sqitch/Engine/pg.pm`,
  `lib/App/Sqitch/Command/verify.pm`, `etc/templates/deploy/pg.tmpl` (primary).
- Alembic, `sqlalchemy/alembic` at `c18f7eb`: `alembic/runtime/migration.py`,
  `alembic/command.py`. Django, `django/django` at `6016ff9`: `db/migrations/recorder.py`,
  `migration.py`, `core/management/commands/migrate.py`. Rails, `rails/rails` at `7cd7f9f`:
  `activerecord/lib/active_record/migration.rb`, `schema_migration.rb` (primary).
- pgroll, `xataio/pgroll` at `448b29b`: `README.md`, `pkg/state/init.sql` (primary). Reshape,
  `fabianlindfors/reshape` at `1c52737`: `README.md`, `src/db.rs` (primary).
- The audit's repros, timings and full commit ids:
  [research log, 2026-12-07](../research-log/2026-12-07-schema-contracts-audit-against-flyway-liquibase-atlas-sqitch.md).
- PostgreSQL 16 documentation: `CREATE VIEW` (a view's columns cannot be dropped by
  `CREATE OR REPLACE VIEW`), `DROP COLUMN` with dependent views, advisory lock functions,
  `pg_current_xact_id`, and `format_type`. The behaviors in §5 for Postgres were exercised by
  [examples/dx-federation/acceptance.py](../../examples/dx-federation/acceptance.py).
