# Federation under load: results

*About the box. The bars are in [README.md](./README.md) and were not changed after the first
run.*

**Conclusion.** The fixes in D01M8X0H9P09W6332VHGZZ5RQXN took the federation from 4 to 7 of 10
bars. Every bar's measurement improved except two. B6 is set by the refresh interval and did not
change. B10's growth rose, because it follows the data the soak adds. Three bars still fail:
- B5 is 5.33 ms against a bar of 3.8 ms. The bar is twice B1's p95, and B1 became 21 times faster.
- B7 has every source read without error, but its data counts as stale.
- B10 grows with the records its writer adds.

Each failure is published as measured. The diagnostics below show that all three are flaws in
how the bar was written rather than limits of Seikika. The bars stay as written.

## Machine

4 CPUs, Linux 6.18 x86-64, a release build of `seikika` 0.5.0 and oha 1.14.0, all on one machine
with Postgres 16 and OpenFGA 1.22.1. The baseline is commit 51bd075 (before the fixes), built and
run on the same machine on the same day. Each column is one run of every bar
(`--soak 120 --soak-fixed 120`).

## Bars

| Bar | Pass | Baseline (51bd075) | After the fixes | Verdict |
|---|---|---|---|---|
| B1 `payments` report, 16 connections | p95 ≤ 50 ms, no errors | 40.12 ms at 572 req/s | 1.91 ms at 14,827 req/s | PASS → PASS |
| B2 `company` 304s | p95 ≤ 10 ms | 0.78 ms at 34,413 req/s | 0.55 ms at 64,991 req/s | PASS → PASS |
| B3 60 × 400-service parent, full report | p95 ≤ 250 ms | 161.22 ms, RSS 553 MB | 145.47 ms, RSS 555 MB | PASS → PASS |
| B4 the same parent, 304s | p95 ≤ 10 ms | 680.57 ms at 36 req/s | 1.47 ms at 17,980 req/s | FAIL → PASS |
| B5 `payments` with 20 writes/s | p95 ≤ 2 × B1's p95, no errors | 45.25 ms (bar 80.2), 32 reads 503 | 5.33 ms (bar 3.8), no errors | FAIL → FAIL |
| B6 write in `payments` to `company` | p95 lag ≤ 6 s | 2.03 s | 2.03 s | PASS → PASS |
| B7 100 parent sources polling `payments` every second | p95 ≤ 50 ms; 100 fresh; parent ≤ 0.5 core | 5,926 ms; 0 fresh; 0.00 core | 16.87 ms; 0 fresh; 0.07 core | FAIL → FAIL |
| B8 Postgres stopped for 7 s, 8 clients | slowest ≤ 3 s, all non-200s 503 with `Retry-After` | 15.02 s, 503s and client timeouts | 2.03 s, 200s then 503s | FAIL → PASS |
| B9 first 200 after Postgres starts | ≤ 5 s | 12.53 s | 0.29 s | FAIL → PASS |
| B10 120 s soak | RSS growth ≤ 15 % per server | company 84.8 % | company 113.8 %, division 73.8 % | FAIL → FAIL |

B6's "p95" is the nearest-rank value of 10 lags as registered, which is the second largest. The
largest lag was 2.66 s in the baseline and 2.04 s after, both inside the bar.

Two earlier runs, on builds partway through the fixes, are kept as found:

| Build | B5 | B8 | B9 | Bars passed |
|---|---|---|---|---|
| Before the coherent-read check knew an outage from a race | 4.7 ms (bar 4.5) | 5.94 s, every answer 200 | 5.10 s | 5 |
| Before concurrent reads shared decisions | 5.54 ms (bar 4.3) | 6.64 s | 5.45 s | 5 |

## What the failures mean

**B5: the bar is relative, and its reference moved.** The bar was written as "twice B1", to
measure what writes cost a reader. After the fixes, B1's p95 fell from 40.12 ms to 1.91 ms, so
the bar fell from 80.2 ms to 3.8 ms. With writes, the p95 is now 3.4 ms above B1's, against
5.1 ms above it before, and no read failed (the baseline had 32 reads answered 503). Under the
bar as written, B5 fails.

**B7: the bar measured the age of the data, not the reads.** Each of the 100 sources has
`maxStaleness: 10s`. A source is fresh only when both its last read and its data's `asOf` are
within that (design §7.1), and the herd's child had not been written for 85 s. The diagnostics
show `staleWithoutError: 100` and `dataAgeSeconds: 85`. Every source read the child without
error, and `payments` answered the herd at a p95 of 16.87 ms, against 5.9 s before. The fresh
count would only pass with a writer running during B7. As written, B7 fails.

**B10: memory follows the data the writer adds.** The soak's writer adds new records all the
time, so the servers have more to hold at the end. A diagnostic soak (`--soak-fixed 120`)
rewrites the same 20 records instead. Over its 120 s, no server's RSS grew: four fell by 0.7–9.4 % and `data` held level.
Over its second half, the largest change was `company` at +5.9 %. That is no sign of a leak. The
bar did not separate growth with the data from a leak, so B10 fails as written. Samples every
10 s are in the JSON output.

## What the B8 investigation found

After the first fixes, B8 and B9 passed alone but failed after the soak (5–6.6 s and 4–5.5 s).
Per-request timings in one probe showed what was happening:
- Every read that started while Postgres was down answered 503 after 2.00 s.
- The slow answers were 200s. They came from reads that started in the outage's last second,
  and they arrived several seconds after Postgres came back.
- That delay grew with the catalog: 3.8 s at about 300 services and 5.3–8.3 s at about 600.

The server log showed the cause. The soak's last write had published a new snapshot, and eight
readers missed the decision cache together. Each ran every check of a 600-service catalog
through OpenFGA, so the authorizer did each check eight times over. The outage only exposed
it. The same cost appears whenever many readers meet a new snapshot.

A first guess was wrong: OpenFGA's 3 s request timeout (`--request-timeout`, v1.22.1). With
`OPENFGA_REQUEST_TIMEOUT=1s`, B8 got worse (8.18 s against 5.45 s in the paired run).

The fix shares the cache as it fills. The first read to miss a tuple asks OpenFGA, and the
others wait for that answer. Unit tests check four things:
- Eight readers ask each tuple once.
- A cancelled read hands its tuples on.
- A failed check makes the waiting reads ask again.
- A tuple repeated within one read is answered both times.

Removing the claim or the wake-up fails them.

The investigation also found that the snapshot loop read an unreachable store's version as 0.
It then tried a full recompute whenever the loop came round during an outage. The loop now waits
and looks again. This fix is not measured on its own: the probe after it, without the shared
cache, was still 5.3 s.

## Catalog size

The fixes also stopped the coherent-read check from discarding the decision cache in Postgres
mode: decisions are now cached within a fenced read (design §8). Probe: the `payments` report,
16 connections, warm cache.

| Services in `payments` | Before | After |
|---|---|---|
| 3 | 393 req/s | 14,203 req/s |
| 103 | 11.8 req/s | 4,197 req/s |
| 303 | 4.5 req/s | 1,430 req/s |

The first read after a new snapshot still costs one OpenFGA check per entity it shows. A single
cold read of about 600 services took 0.3–0.6 s, and concurrent readers now share that cost.

## Reproduce

```sh
cargo build --release -p seikika-cli
SEIKIKA_OPENFGA_BIN=/path/to/openfga OHA=/path/to/oha \
  python3 experiments/federation-load/load.py --soak 120 --soak-fixed 120 --out results.json
```

The bar results go under `bars`, and the diagnostics (`B10-fixed-records`, B7's `staleWithoutError`
and `dataAgeSeconds`, B10's samples) under `diagnostics` and in each bar's `measured`. Diagnostics
never change a bar's verdict.
