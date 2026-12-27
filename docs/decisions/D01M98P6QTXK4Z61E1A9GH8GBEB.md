---
id: D01M98P6QTXK4Z61E1A9GH8GBEB
decided: 2026-12-07T16:44:04Z
---

# Schema contracts are a core storage capability, checked in CI

## Decision Outcome

**When clients of different versions share a database, the schema is a contract. Seikika
declares one in a `schema-contract.yaml` file: an append-only list of migrations, each with the
oldest writer and reader level it still serves, and the relations clients rely on, tables for
writers and views for readers. `seikika-store` loads and compares contracts; `seikika contract`
checks a file, migrates and verifies a Postgres database, and prints guard SQL a client runs in
its own transaction. CI checks every contract against the pull request's merge base
(`mise run check:schema-contracts`), so an applied migration never changes and a breaking change
must raise a level. Adapters such as the DX example are built on it, not beside it.**

1. **A shared database is an integration channel.** Several clients evolve at their own pace and
   still need to trust what they read. Without stated levels, an older client writes rows a newer
   schema no longer expects, or reads views that changed under it.
2. **The rules belong in one place.** The DX example kept its own ledger and checks in Python.
   The same rules apply to Seikika's own `seikika` schema and to any store a federation adapter
   writes, so they are written once, in Rust, and tested once.
3. **A compatibility check before merge is cheaper than drift found in production.** Schema
   registries check a new schema against the last before it is registered. A contract file in git
   gets the same check against the merge base.
4. **Rejected: a migration framework (Flyway, sqitch, Atlas).** They apply and track migrations
   well, but none states which client levels a change keeps serving, and each is another tool in
   every adapter's runtime. The ledger here is small and its format is part of the contract.
5. **Rejected: keep the contract per adapter.** See 2.

## More Information

**Status:** ✅ Built for Postgres. `PgStore` declares its migrations as a contract and CI checks it,
but does not keep the ledger at start-up yet. The guarantees that rely on Postgres (views that
block dropping their columns, advisory locks, transactional DDL) do not carry to every database.

**Where:** [design/schema-contracts.md](../design/schema-contracts.md),
`crates/seikika-store/src/schema_contract.rs`, `crates/seikika-cli/src/contract.rs`
