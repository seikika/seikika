# Operations rehearsal: results

*About the box. The bars are in [README.md](README.md). Ten were set before the first run. The
eleventh, `two_instances`, was added after a load test found its fault.*

**Conclusion.** The effort branch met 1 of 11 checks before this work and meets 11 of 11 after it.
Two limits remain, both under [Limits](#limits): changes every half second on a small machine, and
portals that ask OpenFGA for every check.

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

- **A change every half second.** With one change every 10 s, none of 5,876 reads failed and the
  p99 was 116 ms. With one every 0.5 s, 15 to 150 of about 7,100 reads failed in each of six runs
  of 30 s on a later build, with a p99 of 1.6 to 4.7 s. Each instance then recomputes the catalog without a pause.
  Ten or thirty database connections per instance made no difference that stood out from the noise.
- **`SEIKIKA_AUTHZ_CHECKS=openfga`.** With this setting almost every read failed on this machine
  under a load that the default serves. The released 0.19.0, which always works that way, failed
  the same way. Use the default unless the portal is small.
- **One machine.** Nothing here was measured on separate hosts or over a real network.
