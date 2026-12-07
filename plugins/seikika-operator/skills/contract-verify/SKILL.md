---
name: contract-verify
description: >-
  Checks that a client at a schema contract's level may write or read a Postgres database: the ledger matches the file and admits the level, and every declared relation has its columns and types. Use before a reader or writer relies on a shared database, or to diagnose drift.
---

# seikika contract verify

1. Put the database URL in an environment variable and name it with `--database-url-env`.
2. Pass `--as writer` or `--as reader`. A reader may use a store whose newer migrations raised
   only `minWriter`.
3. Exit 0 prints the store's level. Exit 1 refuses and names the problem: `ledger.behind`
   (migrate first), `ledger.newer` (upgrade the client), `ledger.drift`, `relation.drift` (a
   declared column is missing or has another type). Exit 2 could not reach the database.

```
seikika contract verify crates/seikika-dx/contract/schema-contract.yaml --as reader --database-url-env DX_DATACLOUD_READ_URL
```

Do not edit the contract file to match a drifted database. Find who changed the schema outside a
migration, and restore it or record the change as a new migration.
