# Schema Contracts: A Shared Database Is an Integration Channel

*Status: built ([D01M98P6QTXK4Z61E1A9GH8GBEB](../decisions/D01M98P6QTXK4Z61E1A9GH8GBEB.md)) in
`crates/seikika-store/src/schema_contract.rs` and `seikika contract`, for Postgres. This document
is about the box: how Seikika keeps a database that several clients share trustworthy while each
evolves. It adds no tool.*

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

## Sources

- Martin Fowler, IntegrationDatabase (bliki), on a shared database as integration (secondary).
- Confluent Schema Registry documentation, compatibility types BACKWARD, FORWARD and FULL
  (secondary, from training knowledge).
- Flyway documentation, schema history table and checksums (secondary, from training knowledge).
- PostgreSQL 16 documentation: `CREATE VIEW` (a view's columns cannot be dropped by
  `CREATE OR REPLACE VIEW`), `DROP COLUMN` with dependent views, advisory lock functions, and
  `format_type`. The behaviors in §5 for Postgres were exercised by
  [examples/dx-federation/acceptance.py](../../examples/dx-federation/acceptance.py).
