# seikika-store

[Check a portal change against its previous state](https://seikika.com/operators/portal/).

Stores raw connector records and values that Seikika manages. It gives the derivation
pipeline a consistent input snapshot.

## Where to start

Use `MemStore` for in-memory fixtures and `PgStore` for Postgres-backed portals. The crate
also loads newline-delimited JSON fixtures.

- [Deploy a shared portal](https://seikika.com/operators/deploy/)
- [Rust API source](https://github.com/seikika/seikika/blob/25a208a3bc1a97f184588c512afcb12d636ce7be/crates/seikika-store/src/lib.rs)
- [Build and check Seikika](https://seikika.com/start/run/)
