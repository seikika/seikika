# Operations rehearsal: results

*About the box. The bars are in [README.md](README.md). Ten were set before the first run. The
eleventh, `two_instances`, was added after a load test found its fault.*

**Conclusion.** The effort branch met 1 of 11 checks before this work and meets 11 of 11 after it.
What remains is under [Limits](#limits): slower reads while the catalog changes every half second,
and portals that ask OpenFGA for every check.

## Machine

4 CPUs, 15 GB, Linux x86-64. The portal, Postgres 16, OpenFGA 1.22.1 and the load generator share
it. The catalog has 1,000 components and the people and teams that own them. Both columns are release builds, one run each. "Before"
is commit 7fdb90da with the released 0.19.0 as the previous release. "After" is commit 1f24f1e0.

## Checks

| Check | Before | After | Verdict |
|---|---|---|---|
| `stop` | 12 requests cut without an answer | None cut, ends in 0.62 s | FAIL → PASS |
| `postgres_down` | Slowest failed read 4.0 s | 2.0 s, each a 503 with `Retry-After` | FAIL → PASS |
| `postgres_frozen` | Slowest failed read 4.0 s | 2.0 s | FAIL → PASS |
| `postgres_read_only` | Reads go on, a write gets a 500 | A write gets a 503 with `Retry-After` | FAIL → PASS |
| `openfga_killed` | 8,388 of 8,772 reads got a 502, and every read 10 s later | OpenFGA starts again, no failed read | FAIL → PASS |
| `slow_clients` | 1,500 idle connections are never let go | Let go after 30 s | FAIL → PASS |
| `two_instances` | 96 of 71,718 reads got a 503 | None of 57,349 | FAIL → PASS |
| `growth` | 2,001 input versions kept after 2,000 changes | 740, memory 1.04 times the first half | FAIL → PASS |
| `restore` | Same catalog, issued token works | The same | PASS → PASS |
| `upgrade` | The new build never becomes ready | Ready in 1.84 s, and 0.19.0 again after it | FAIL → PASS |
| `signals` | None of the four questions answered | All four questions answered | FAIL → PASS |

The rollback step of `upgrade` changed after the first run: it now waits for the old release to
serve the catalog rather than only to start. The bar did not change.

`upgrade_policy.py` starts five portals from this repository on databases written by 0.17.0 and by
0.19.0. All ten go on by themselves with the same files. All ten refuse a changed policy until the
operator approves that one.

## Limits

These come from three instances behind HAProxy with 10,000 components, on the same four CPUs.

- **A change every half second.** With one change every 10 s, none of 7,136 reads failed and the p99
  was 167 ms. With one every 0.5 s for a minute, none of 26,562 reads failed in two runs, but the
  p99 was 1.4 s: each instance then recomputes the catalog without a pause, and readers wait for it.
  An earlier version of this page called up to 2% failed reads here a limit. They were two faults.
  A read that raced a change asked OpenFGA about everything before it ran again. An instance that was
  behind for 30 s called itself not ready, although it kept publishing. Both are fixed.
- **`SEIKIKA_AUTHZ_CHECKS=openfga`.** With this setting almost every read failed on this machine
  under a load that the default serves. The released 0.19.0, which always works that way, failed
  the same way. Use the default unless the portal is small.
- **A slow link to the database.** With 25 ms added in each direction and a change every 2 s, the p99
  was 2.5 s and 3.1 s in two runs. A read then took three round trips and an instance that follows
  another about twenty. After most of them were removed, four runs gave 0.37 s to 0.71 s, but nine
  independent ones stayed below 1 s only three times and took 2.4 s to 5.0 s in the others. Two
  instances that published at the same time could make one of them write every permission again. It
  now writes only those that differ, and nine of nine independent runs gave 0.57 s to 0.84 s. No read
  failed.
- **A lost database host.** Another host takes over after 5 s, while the old connections stay open
  and silent. Changes were accepted again 1.7 s later in three of four runs. In the other run that
  took 17.5 s, because a query that was under way waited for an answer without a limit. Such work now
  ends once another question has found the silence. All four runs since then met the bar of 15 s.
- **A synchronous standby that is away.** Postgres then holds every commit. With four changes a second
  for 34 s, the waiting ones took all connections, and 24 of 1,262 reads failed. Two connections are
  now kept for reads: none of 2,003 failed, and each change that waited got a 503 within 26 s.
- **Reads while the catalog changes every 2 s.** They wait for an instance that has not worked out
  the change yet. The p99 was 429 ms and 446 ms. Since all instances start on a change together it was
  209 ms and 218 ms, measured in turns with the build before.
- **One machine.** Nothing here was measured on separate hosts or over a real network.
