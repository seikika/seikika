---
date: 2026-12-08
commit: 3ffa8f36c50d2793c4d2b5692f67606eaf7f29ce
---

# Federated catalog capacity on PostgreSQL

The release build passed every budget through **1,024 Service rows with 256 extra
fields per Service**. A small Probe query crossed its 100 ms p95 budget at **1,536
Service rows** when it shared the primary portal with 15 filtered Service queries/s.
The same Probe query alone still had a p95 of 7.4 ms. The grid rendered all 1,536
rows in 1.20 s and opened every grouping level. At **2,048 Service rows**, the
primary portal published a 20.64 MiB report and the division rejected it at the
16 MiB per-source limit. A shorter follow-up bracketed the publication cutoff
between **1,568 rows delivered** and **1,584 rows rejected**.

| Service rows | Populated extra values | Root report MiB | Root report p95 | Service query p95 | Probe p95 idle / busy | Grid ready | Slowest expansion | Lighthouse | Outcome |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 256 | 52,429 | 3.65 | 36.2 ms | 39.3 ms | 3.6 / 31.3 ms | 0.59 s | 145 ms | 83 | Pass |
| 1,024 | 209,716 | 13.93 | 234.1 ms | 119.6 ms | 7.9 / 86.4 ms | 1.05 s | 120 ms | 64 | Pass |
| 1,536 | 314,573 | 20.79 | 231.3 ms | 148.5 ms | 7.4 / 106.7 ms | 1.20 s | 109 ms | 63 | Busy Probe p95 |
| 2,048 | 419,430 | — | — | — | — | — | — | — | Division rejected primary publication |

The HTTP windows delivered 100 root reports, 150 Service queries, and 200 Probe
queries per Probe window at each renderable tier. All returned 200. Browser
columns are medians of three fresh Chromium runs. At 1,024 rows, individual
Lighthouse scores were 52, 64 and 64, and grid-ready measurements ranged from
1.03 to 1.89 s. The published row-count check prevented an old 200 response from
counting as a successful navigation at the rejected tier.

## Publication cutoff follow-up

This follow-up used four-second HTTP windows and one Chromium sample per tier.
It passed at 1,568 Service rows with a 1.36 s grid-ready time, a Lighthouse score of
62, and a 66.6 ms busy-Probe p95. The row counts bracketed the cutoff between
321,126 and 324,404 populated extra values. At 1,584 rows the primary's
16,757,243-byte publication still fit within 16 MiB. The root rejected the
division's assembled publication. The shorter windows give a second observation of Probe latency.
Use the longer sweep's 1,024-row tier as the initial passing latency baseline.

```sh
python3 experiments/federation-load/catalog_load.py --profile scale --runner codex-cloud \
  --tiers 1568,1584,1600 --seconds 4 --browser-runs 1 --continue-after-breach \
  --out /tmp/catalog-publication-bracket
```

## What bounded the workload

- At 1,536 rows, the primary and peer publications were 15.50 MiB and 5.20 MiB.
  The root returned a larger assembled response because the size cap applies to
  each fetched source. The primary's next snapshot at 2,048 total Service rows
  had 1,624 local records including its Probe and auxiliary kinds. Its recompute
  completed in 535 ms and its report endpoint returned the oversized body.
  [Federation fetch limit](../../crates/seikika-api/src/report/publications/fetch.rs#L130)
- The mixed-read result establishes cross-kind interference at this load. The
  filtered entity API enumerates and filters a published snapshot in Rust.
  The primary's PostgreSQL counters stayed at 15 shared blocks read across each of
  the 1,024- and 1,536-row measurement windows, while shared-block hits increased
  by 37,322 and 22,366. These cumulative counters include authorization and refresh
  traffic. The experiment establishes the publication and cross-kind limits for
  this workload. A SQL indexing decision needs a separately attributed storage profile.
  [Entity query path](../../crates/seikika-api/src/routes.rs#L340)
- At the rejected tier, the fixture contained 419,430 populated extra values plus
  the core fields. Every reachable publication identified its backing store as
  PostgreSQL. The test exercised the shared input schema and the embedded browser
  grid through separate production entry points.

## Reproduce

The Codex Cloud run shared a four-vCPU quota and 16 GiB cgroup limit across PostgreSQL
16.16, OpenFGA 1.22.1, Seikika 0.8.0, oha 1.14.0 and Chromium 156.0.8078.79.
Lighthouse 13.0.1 ran under Node 24.22.3 with Puppeteer Core 24.43.1. The browser used
desktop emulation and the runner's actual CPU and network timing. The Seikika release
binary SHA-256 was `42363784b8992b472967f56d834226917ad23d5d6d6a15ca2dab22d10c5a3bbd`.

Follow the [harness runbook](../../experiments/federation-load/CATALOG.md) to build and
provision tools, then run this sweep from the checkout root.

```sh
python3 experiments/federation-load/catalog_load.py --profile scale --runner codex-cloud \
  --tiers 256,1024,1536,2048,4096 --continue-after-breach --out /tmp/catalog-scale
```

The run stopped at 2,048 because increasing the rows would further enlarge the
rejected source publication. Inspect `results.json`, the per-stage oha JSON, and
the per-navigation Lighthouse HTML and JSON. The initial 64-field smoke profile
also passed with a 512.7 ms grid-ready time and Lighthouse score of 88.

## Smoke ratchet calibration

The reference smoke run and two repeated runs of the same binary all met their
absolute budgets. Report p95 varied from 21.7 to 53.1 ms. Grid-ready time ranged
from 509 to 729 ms. The initial 10 ms report and 100 ms grid-ready noise floors
flagged these repeat measurements. The initial shared-runner floors are now
50 ms and 250 ms respectively, with the 25% relative allowance and workload
budgets held fixed. Comparing the saved artifacts with those floors accepted
the observed variation. A simulated increase to 100 ms report p95 and a
previously passing tier marked as failed both triggered the comparison. The
end-to-end replay with those floors passed at 35.0 ms report p95 and 523 ms
grid-ready time.

## Verification

The embedded UI and locked release CLI built successfully. Ruff, Python bytecode
compilation, Node syntax checking, Yamark, actionlint and the research-log check
passed. Fixture determinism, correct and broken response grading, and a synthetic
reference regression were also checked. The weekly workflow and manual smoke
dispatch were validated locally.
