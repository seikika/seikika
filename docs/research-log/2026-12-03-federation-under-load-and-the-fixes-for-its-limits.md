---
date: 2026-12-03
pr: 339
commit: 8c63516931
---

# Federation under load, and the fixes for its limits

`experiments/federation-load/load.py` (oha 1.14.0, Postgres 16, OpenFGA 1.22.1, a release build,
4 CPUs shared by everything) ran ten bars that were written before the first run. They were run
against the federated-storage company at 51bd075 and again after the fixes in
D01M8X0H9P09W6332VHGZZ5RQXN: 4 then 7 of 10 pass. Measured:
- `payments` p95 40.12 ms → 1.91 ms;
- a 60-child parent's 304 p95 680.57 ms → 1.47 ms;
- the slowest answer while Postgres was down 15.02 s (client timeouts) → 2.03 s (503 with
  `Retry-After`);
- the first 200 after Postgres returned 12.53 s → 0.29 s.

B5, B7 and B10 still fail as written. Diagnostics show bar flaws:
- B5's bar is relative to a B1 that got 21 times faster.
- B7's 100 sources were all read without error, but their data was 85 s old against a 10 s
  `maxStaleness`.
- B10's growth follows the records the soak adds. With 20 records rewritten, no server's RSS grew.

Details are in [the results](../../experiments/federation-load/RESULTS.md).

Found along the way:
- **Migration 0006 was not applied.** It was missing from `MIGRATIONS`. The test
  `every_migration_file_is_applied_in_order` now compares the directory with the list.
- **The decision cache was off with Postgres,** so a read cost one OpenFGA check per entity
  (4.5 req/s at 303 services). It is now used inside the coherent-read fence (1,430 req/s).
- **Reads of a new snapshot each ran every check.** After a long soak, B8 and B9 failed at 5–8 s.
  Per-request timings and the server log showed eight readers repeating the same OpenFGA checks.
  A first guess, OpenFGA's 3 s request timeout, was refuted: setting it to 1 s made B8 worse
  (8.18 s against 5.45 s). Sharing each tuple's check among concurrent readers brought B8 to
  2.03 s and B9 to 0.29 s.
- **The snapshot loop read an unreachable store's version as 0.** It now waits and looks again.
  This is not measured on its own.

Mutation checks failed the new tests on the unfixed code:
- the coherent-read retry: a read built on a replaced snapshot is built again;
- the report ETag following a child publication;
- the shared decision claims: removing the claim fails two tests, and removing the wake-up hangs
  the waiters.

`scripts/federation-storage-acceptance.py` passed 26 of 26 cases, three of them new: a scoped
read token, a parent killed while its child is down, and a summary read. The authz suite and the
M2 and M3 acceptance scripts pass with the fenced cache.
