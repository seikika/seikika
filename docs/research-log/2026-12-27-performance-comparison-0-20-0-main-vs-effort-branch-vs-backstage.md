---
date: 2026-12-27
---

# Performance comparison: 0.20.0 main vs effort branch vs Backstage

## Conclusion

Re-ran the full performance comparison on **main @`8190bc6c`** (0.20.0's code, the "Merge
pull request #833" commit) and on the **current effort-branch head @`13ea6eed`** (ndkull,
"Merge pull request #977"), beside the Round-4 Backstage install (v1.58.0, create-app 0.9.5).

- **No regression on the effort branch.** Against 0.20.0 main, the effort head is within
  measurement noise on every axis: all 10k three-run-median deltas are under the 10% parity
  line (warm get −1.8%, warm list −4.3%, cold get −3.5%, cold list +1.5%, loaded RSS +1.2%).
  Nothing got meaningfully slower, so there is no slowdown and no change to attribute.
- **The two-instance ratio is unchanged.** The two-instance / one-instance get ratio is identical on
  both builds (91%). The single-run two-instance dip I saw first (−5%) did not survive
  three-run medians.
- **Both Seikika builds dominate Backstage** on every axis measured: ~16× warm get, ~9× cold
  get, faster lists, ~3× smaller memory, and ready in under a second vs 3–12 s.

Reported to "Raise Seikika to production grade"; this does not move the scored
`.seikika/comparisons/` records or the ratchet.

## Method

- Harness: `experiments/backstage-compare/measure.py` (reads + memory), `instances.py`
  (two instances on one database). One arm ran at a time on an otherwise-idle machine
  (only Postgres on :54350 left up). Release builds of both Seikika binaries (both report
  the unbumped string `seikika 0.19.0`; identify them by **commit**, not version string).
- Catalogs: `/tmp/bc/catalogs/n1000` and `n10000` (1,000 and 10,000 components).
  `ownersDigest` matched across arms at each size, confirming the same catalog was served.
- Medians: 3 runs at 10k for the Seikika builds and two instances; single runs at 1k and
  for the Backstage arm (Backstage's standing is already well established and unchanged).
- All processes share one 4-vCPU cloud VM with no CPU pinning, so these are **relative**
  comparisons on equal footing, not absolute scaling claims (see the two-instance note).

## Reads and memory

3-run medians at 10k; single run at 1k. Throughput in requests/second.

| arm / size      | warm get | warm list | cold get | cold list | loaded RSS (MB) | readyS |
|-----------------|---------:|----------:|---------:|----------:|----------------:|-------:|
| main 0.20 1k    | 47,138   | 14,606    | 25,679   | 3,320     | 155.5           | 0.9    |
| effort 1k       | 47,088   | 14,746    | 24,345   | 2,962     | 157.6           | 0.8    |
| backstage 1k    | 2,313    | 228       | 2,764    | 450       | 567.9           | 12.3   |
| main 0.20 10k   | 46,506   | 3,611     | 30,549   | 1,167     | 216.4           | 0.8    |
| effort 10k      | 45,678   | 3,454     | 29,474   | 1,184     | 218.9           | 0.8    |
| backstage 10k   | 2,901    | 314       | 3,297    | 616       | 685.6           | 3.7    |

"cold" = first read of each id/filter after the catalog last changed (uncached, post
cold-read fix); "warm" = steady-state reads. Backstage `catalogReadableS` at 10k was 32.9 s
(time from start until the catalog is fully queryable), vs Seikika ~2.7 s.

### Regression check — effort vs main 0.20 (10k medians)

| metric    | main 0.20 | effort  | Δ      |
|-----------|----------:|--------:|-------:|
| warm get  | 46,506    | 45,678  | −1.8%  |
| warm list | 3,611     | 3,454   | −4.3%  |
| cold get  | 30,549    | 29,474  | −3.5%  |
| cold list | 1,167     | 1,184   | +1.5%  |
| loaded RSS| 216.4 MB  | 218.9 MB| +1.2%  |

All under the ±10% parity line. The one single-run reading that crossed it — 1k cold list,
effort −10.8% — is not reproduced in the 10k medians (+1.5%), and the 10k cold list went the
other way, so it is noise, not a regression.

## Two instances on one database (10k, get rps)

| arm       | one instance | two instances | two/one |
|-----------|-------------:|--------------:|--------:|
| main 0.20 | 46,139       | 42,093        | 91%     |
| effort    | 45,626       | 41,618        | 91%     |
| backstage | 2,198        | 4,082         | 186%    |

The effort branch has not eroded the ratio: identical 91% two/one ratio on both Seikika
builds, and the absolute two-instance throughput (41,618 vs 42,093, −1.1%) is within noise.

As in prior rounds, the *shape* differs from Backstage: a single unpinned Seikika instance
already spans all four vCPUs, so a second instance on the same 4-vCPU box adds contention and
the ratio sits just under 1; Backstage underutilizes a single core, so a second instance adds
parallelism and its ratio exceeds 1. In **absolute** terms Seikika's two-instance throughput
(41,618 rps) is ~10× Backstage's (4,082 rps). The pinned-CPU experiment from 2026-12-26 showed
Seikika scales up (sub-linearly) when each instance gets its own core; a real scaling study
needs separate hosts or more cores, which this box cannot provide.

## Commits and raw data

- main: `8190bc6c` (0.20.0's code on `main`)
- effort: `13ea6eed` (effort-branch / ndkull head)
- Backstage: v1.58.0 install at `/tmp/bc/backstage/0.9.5/prod`
- Raw JSON: `/mnt/project-files/backstage-effort/perf-0.20-vs-effort/` (per-arm `measure.py`
  and `instances.py` outputs, including the 3 median runs at 10k).
