---
name: contract-migrate
description: >-
  Applies a schema contract's missing migrations to a Postgres database with their ledger rows, then verifies it as a writer. Use when a writer deploys or first uses a shared database.
---

# seikika contract migrate

1. Put the database URL in an environment variable; never pass it as an argument. Name the
   variable with `--database-url-env` (default `DATABASE_URL`).
2. Run it on the contract file the client ships with. It takes the contract's lock, applies the
   migrations the ledger lacks in one transaction, and verifies the result as a writer.
3. Exit 0 prints what it applied and the store's level. Exit 1 refuses: drift (an applied
   migration's checksum differs), a missing schema, or a store whose newer migrations no longer
   admit this writer. Exit 2 could not reach the database or a migration failed; the transaction
   rolled back.

```
DX_DATACLOUD_URL=… seikika contract migrate crates/seikika-dx/contract/schema-contract.yaml --database-url-env DX_DATACLOUD_URL
```

A store ahead of the file is left alone while it still admits this level: upgrade the client when
it refuses. Error messages never include the URL's password.
