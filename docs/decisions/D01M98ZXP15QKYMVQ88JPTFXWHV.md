---
id: D01M98ZXP15QKYMVQ88JPTFXWHV
decided: 2026-12-07T21:10:00Z
---

# A migration is checksummed byte for byte, runs inside the migrator's transaction, and names nothing reserved

## Decision Outcome

**`seikika contract check` refuses a migration file that has a carriage return or a byte order
mark, that controls the transaction (`BEGIN`, `COMMIT`, `ROLLBACK`, `END`, `ABORT`, `START`,
`PREPARE TRANSACTION`), or that runs a statement Postgres refuses in a transaction block
(`… CONCURRENTLY` on an index, `VACUUM`, `CREATE DATABASE`, `ALTER SYSTEM`). It refuses a
schema, ledger or relation named with a Postgres reserved word. `migrate` checks after each file
that its transaction is still the one it began, and stops before that file's ledger row if not.
`verify` reads column types with `search_path` set to `pg_catalog`, and the guard is one query
however many migrations there are.**

1. **The checksum names the bytes Postgres ran.** Flyway and Liquibase normalize line endings
   before hashing, and Liquibase carries a checksum version so that it can change the rule. Hashing
   raw bytes and refusing CR and BOM at `check` keeps every existing ledger valid and fails before
   merge, naming the file, instead of as drift against a live store. `*.sql text eol=lf` in
   `.gitattributes` keeps checkouts from adding CRs.
2. **A run is all or nothing.** A `COMMIT` inside a file (Sqitch's deploy template wraps every
   script in one) committed half a run and released the contract's lock in the audit. `check`
   finds the statements a file shows. A procedure that commits is caught at `migrate` by
   `pg_current_xact_id()`.
3. **A contract never needs quoting rules.** Names are interpolated unquoted. A reserved word,
   such as `user`, passed `check` and failed `migrate`.
4. **A result must not depend on the role.** `format_type` leaves out the schema of a type on the
   search path, so the same database passed or failed `verify` by the role's settings.
5. **A guard costs the same at migration 1000 as at 10.** One `SELECT` per migration cost
   41.8 ms a transaction at 1000 migrations; one query against a `VALUES` list costs about 5 ms,
   with the same messages.
6. **Rejected: normalize line endings, as Flyway and Liquibase do.** Changing the rule later needs
   a checksum version and re-hashing every ledger.
7. **Rejected: quote every identifier.** Refusing reserved words keeps the SQL a reader writes
   against the views the same as the contract's names.

## More Information

**Status:** ✅ Built, with unit tests in `crates/seikika-store/src/schema_contract/` and Postgres
tests in `crates/seikika-store/tests/schema_contract_pg.rs`, run by `scripts/m2-acceptance.sh`.

**Where:** [design/schema-contracts.md](../design/schema-contracts.md) §7 and §8, the
[audit](../research-log/2026-12-07-schema-contracts-audit-against-flyway-liquibase-atlas-sqitch.md),
`crates/seikika-store/src/schema_contract/sql.rs`
