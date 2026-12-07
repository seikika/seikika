---
name: contract-guard
description: >-
  Prints SQL that a client of a shared Postgres database runs first in each transaction, so the ledger is checked and no migration runs underneath it. Use when writing an adapter that reads or writes a database with a schema contract.
---

# seikika contract guard

1. Run it on the contract file the client ships with, with `--as writer` or `--as reader`.
2. Put its output at the start of the client's own transaction, before any read or write. It takes
   the contract's advisory lock shared and asserts the ledger has this file's migrations with their
   checksums and admits this level.
3. Map an error whose message starts `seikika-contract:` to a refusal: the client is too old, the
   store is behind, or a migration drifted.

```
seikika contract guard crates/seikika-dx/contract/schema-contract.yaml --as writer > guard.sql
psql "$DX_DATACLOUD_URL" -v ON_ERROR_STOP=1 -1 -f guard.sql -f publish.sql
```

The SQL needs no procedural language, so it runs wherever plain SQL does. Regenerate it whenever
the contract file changes; it embeds the migrations' checksums.
