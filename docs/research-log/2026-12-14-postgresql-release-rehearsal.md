---
date: 2026-12-14
---

# PostgreSQL release rehearsal

The [local review](../../.seikika/postgres/README.md) reached Gold on both
cards in the first complete run. These results cover a source build of
0.12.1 at `797f23260cbe7b31b0f66e10e905fb09aea90178` and a staged
candidate at tree `3c871492bdd78edbf896c697ca28a1f237ae5b45`. Run again
for subsequent edits. The release binaries were built with Cargo before
changing the Rust sources and copied into an isolated baseline directory.
Both builds used the same embedded UI assets.

## Before and after

The new [blocked startup test](../../crates/seikika-store/tests/publication.rs)
first exceeded its four-second deadline with the migration advisory lock held.
[PgStore](../../crates/seikika-store/src/pg.rs) now limits lock waits to
one second and individual migration statements to 30 seconds, transaction
locally. A shorter operator setting wins. A blocked start fails and can be
retried after the blocker clears. No applied SQL changed.

The [tool trial](2026-12-14-postgresql-standards-and-tools.md) describes
the temporary PostgreSQL 16.11 build and Squawk license. The release catalog
captured from the old clients has 196 entries. I checked the keys, identity
and sequence defaults, constraints, indexes and view signatures against the
store migrations and DX contract. Fresh and upgraded paths matched. All 14
Squawk warnings came from existing migrations.

## First complete run

I ran `python3 -B .seikika/postgres/check.py --baseline /tmp/pgbase` after
staging the inputs. Both application versions read each other's writes, enforced
a scoped credential and read the current DX publication. The old image wrote
again after rollback. No manual database steps were needed. Recovery took
2.83 seconds with a quiescent backup and preserved the full checkpoint.
The blocked attempt returned in 1.05 seconds. The two clients completed
58,641 transactions with zero errors during the contention window.

| Workload | Median client p95 at 1 client | Median client p95 at 4 clients |
| --- | ---: | ---: |
| Ordered snapshot | 118.953 ms | 137.341 ms |
| Indexed point read | 0.111 ms | 0.220 ms |
| Durable JSONB update | 0.672 ms | 1.124 ms |

These are local observations on the [declared matrix](../../.seikika/postgres/profile.json).
The database workload uses direct SQL against each migrated schema. It
does not estimate served endpoint latency. The exercise uses local development
authentication and synthetic DX fixture identity. It excludes managed backup
services, continuous writes during recovery, external authorization providers,
customer data and other release pairs. A production adoption needs its own
workload and independently approved limits.
