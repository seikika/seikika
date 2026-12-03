# Federated storage: a company whose layers store their own data

*About the box: storage, publications and how they move between portals. See
[federated storage](../../docs/design/federated-storage.md).*

Six portals, four kinds of storage, four transports between them:

| Portal | Keeps its inputs in | Its parent reads it by | Parent audience |
|---|---|---|---|
| `payments` | Postgres (`seikika serve --database-url`) | `url`, as `user:division-reader` | the division's members |
| `division` | memory | `url`, as `user:company-reader` | the company's members |
| `data` | SQLite, through `adapters/sqlite_store.py` (`--store-command`) | `url`, as `user:company-reader` | `group:data-leads` |
| `platform` | nothing: a committed `.seikika/report.json` | `git`, at `main` | public |
| `ml` | a bucket of numbered `report.json.<n>` objects | `command`: `adapters/bucket_read.py` | admins |
| `company` | memory | (the top) | |

`shared/` holds the catalog and the OpenFGA model every portal includes. A service marked
`restricted` is visible only to its owners and the portal's admins, so it never reaches a parent;
scorecard rule details are an owner-only facet, so parents see levels without rules.

## Run it

```sh
cargo build
SEIKIKA_OPENFGA_BIN=/path/to/openfga python3 scripts/federation-storage-acceptance.py --out results.json
```

It needs PostgreSQL 16, git, Python 3 and OpenFGA, uses ports 18081–18085, builds everything in a
temporary directory (`--keep` keeps it) and runs 23 cases on auth, freshness, accuracy,
performance and operations.

`adapters/sqlite_store.py` is the reference store adapter (protocol 1). To write your own, answer
the six requests in `crates/seikika-store/src/exec.rs` and run
`cargo test -p seikika-store --test contract` with your adapter in place of it.
