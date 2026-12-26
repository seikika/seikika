---
date: 2026-12-26
---

# Backstage comparison on effort head 72b2424d, and the two-instance dip

Reran [experiments/backstage-compare](../../experiments/backstage-compare/README.md) on the current
effort head to look for regressions after PRs #865, #870, #878, #879 and newer main landed, and
investigated why a second instance lowered Seikika's cached read speed. Effort-branch build, not a
release, so the scored [`.seikika/comparisons/*.yaml`](../../.seikika/comparisons) do not move.

## What was run

- Seikika: effort branch `claude/project-thread-yg2tk3` @ **72b2424d**, `cargo build --release`
  (`seikika 0.18.0`), OpenFGA v1.22.1. Backstage: the round-4 install (v1.58.0, create-app 0.9.5,
  Node 24.24.0). One 4-vCPU VM, oha 1.10.0 at 16 connections, medians of 3 at 1k and 10k. Raw JSON
  in the project Library (`backstage-effort/results-72b2424d/`).

## Regressions: none; several improvements (seikika, 10k, 15f5f8d0 → 72b2424d)

| Measure | 15f5f8d0 | 72b2424d | Δ |
|---|---|---|---|
| warm get rps / p95ms | 40,293 / 0.59 | 42,955 / 0.54 | +7% / −8% |
| warm list rps / p95ms | 2,777 / 9.29 | 3,465 / 7.39 | **+25% / −20%** |
| cold get rps / p95ms | 22,632 / 0.78 | 27,871 / 0.60 | **+23% / −23%** |
| cold list rps / p95ms | 933 / 21.8 | 1,107 / 19.1 | +19% / −12% |
| rssLoadedMb | 210 | 207 | −1% |

#874 (batch graph traversal, filter relations before buffering) and the #878/#879 work landed without
slowing reads. Security probes unchanged (all four refusals pass). MCP surface grew to 27 tools (24
read-only), adding `panels` (#879 tool panels), `workload_activity` and `workload_logs` (#870);
`mcpToolsListBytes` 14,743, under the 32 KB bar.

## Why a second instance lowered cached reads — it does not, once the host is out of the way

The harness (`instances.py`) holds the **total** offered load fixed at 16 connections and splits it
across both instances, and all processes — two servers, OpenFGA, Postgres and the load generator —
share one 4-vCPU VM. On that setup Seikika's warm 10k get falls from ~43k rps (one instance) to ~39k
(two), while Backstage rises from ~2.3k to ~4.7k.

I pinned each instance to its own core (A→cpu0, B→cpu1) and the load generator to the other two
(cpu2,3) and varied the offered load (10k corpus, warm gets):

| Condition (pinned) | rps |
|---|---|
| one instance, 16 connections | 30,350 |
| one instance, 32 connections | 36,630 |
| two instances, 16 connections total | 42,246 |
| two instances, 32 connections total | 53,831 |
| two instances, 48 connections total | 61,434 |

Two findings:

1. **A single instance is not saturated at 16 connections** — it rises from 30,350 to 36,630 rps when
   offered 32. In a closed loop against a sub-millisecond server, throughput is bounded by
   connections ÷ latency, so at a fixed small connection count the client, not Seikika, is the limit.
2. **Two instances scale up, not down**, once each has a core: 42,246 rps at the same 16-connection
   total that gives one instance 30,350, and 61,434 at 48 connections.

So the harness dip is the shared VM plus the fixed-total-connection method: an unpinned, multi-threaded
(tokio) Seikika instance already spreads across all four cores, so a second unpinned process only adds
scheduler contention without adding capacity. There is **no shared Postgres/OpenFGA/lock bottleneck**
inside Seikika — if there were, pinning could not let two instances reach 61k rps. **No Seikika code
fix is warranted.** The fix belongs in the harness: pin the instances and the load generator to
separate cores, or add a scaling measure (offered load per instance held constant) alongside the
existing interference measure. The scored write-up should state this measured cause rather than the
earlier contention guess.

Raw numbers: `backstage-effort/two-instance-pinning.json` in the project Library.

## Reproduce the pinning experiment

```bash
# effort head built as in the 2026-12-25 entry; Postgres on 54350; env.sh loaded
export PYTHONPATH=experiments/backstage-compare SEIKIKA=$PWD/target/release/seikika
# start A (taskset -c 0) and B (taskset -c 1) on one DB, load the 10k corpus, then
# oha (taskset -c 2,3) against A, then against A+B interleaved, at -c 16/32/48.
```
