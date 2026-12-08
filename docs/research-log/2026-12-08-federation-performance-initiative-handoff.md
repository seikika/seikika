---
date: 2026-12-08
commit: 3ffa8f36c50d2793c4d2b5692f67606eaf7f29ce
---

# Federation performance initiative handoff

The first performance work established separate limits for report publication,
live browser delivery and the PostgreSQL input path. The alternatives review
shortlists a compact HTTP projection, PowerSync and Electric for browser-local
read experiments. The harnesses and evidence here provide a common control for
independent follow-up sessions. No vendor or production redesign has been
selected.

## Start here

| Material | Use it for |
| --- | --- |
| [Local-first alternatives](2026-12-08-local-first-catalog-sync-alternatives.md) | Candidate fit, architecture, visibility and lifecycle requirements, build and operating costs, and vendor sources. |
| [Federation and bandwidth diagram](../../experiments/federation-load/evidence/2026-12-08/federation-bandwidth.png) and [editable notes](../../experiments/federation-load/evidence/2026-12-08/federation-bandwidth.md) | Distinguish database reads, child-to-parent transfers, and live and static browser delivery. |
| [Browser and federation baseline](2026-12-08-federated-catalog-capacity-on-postgresql.md) and [catalog harness](../../experiments/federation-load/CATALOG.md) | Reproduce the four-portal workload, first latency breach, 16 MiB boundary and smoke ratchet. |
| [Native PostgreSQL baseline](2026-12-08-postgresql-catalog-capacity.md) and [database harness](../../experiments/federation-load/POSTGRES.md) | Reproduce the direct SQL stream, keyed read, rewrite saturation and native JSONB boundary. |
| [Preserved evidence index](../../experiments/federation-load/evidence/2026-12-08/README.md) | Exact run summaries, controls, source receipt index and checksums. |
| [Catalog test workflow](../../.github/workflows/federated-catalog-load.yml) | Weekly and on-demand run definitions. The workflow passed local syntax and action lint checks. A hosted GitHub Actions execution remains unverified. |

## Measured boundaries

- **Longer live sweep.** All budgets passed through **1,024 Service rows** with
  256 extra fields. At **1,536 rows** the grid was ready in **1.20 s** and median
  Lighthouse was **63**, while mixed-load Probe p95 crossed the 100 ms budget.
  A shorter follow-up delivered **1,568 rows** and recorded a lower busy-Probe p95.
  Keep the two sample windows distinct when planning a capacity claim.
- **Federation cutoff.** At **1,584 rows** the root refused Division's nested
  publication at the **16 MiB per-source** cap. The primary still fit under the
  cap. At **1,536 rows** the root delivered **20.79 MiB** to the browser from its
  combined sources. These are serialized payload sizes. The runs used loopback
  HTTP. WAN transfer, CDN behavior and a comparable static audit remain open.
- **PostgreSQL.** A separate test read **524,288 Service records** from the real
  migrated schema and streamed **4.68 GB** in **25–26 s**. At that tier four
  indexed-read clients achieved **44,365 TPS**. At 32 clients the rate dropped
  and tail latency rose. A 96-client replay at 65,536 rows confirmed the
  concurrency plateau. A single 256-string JSONB object reached an independent
  native size boundary of roughly **256 MiB**. The physical row-count ceiling
  and application derivation cost at 524,288 rows remain open.
- **Smoke variability.** Replays of the same binary put report p95 between
  **21.7 and 53.1 ms** and grid readiness between **509 and 729 ms**. The
  calibrated reference replay passed. Use its same-runner noise floors for
  regression detection and retain the raw samples.

## Reproduce the control

Use the [catalog tool setup](../../experiments/federation-load/CATALOG.md#run-it)
or the [database tool setup](../../experiments/federation-load/POSTGRES.md#run-it).
Run from the checkout root. Choose fresh output paths. Each harness starts a
disposable loopback cluster. The browser, portals, database and load generator
shared a four-vCPU quota and 16 GiB memory limit in the archived Codex run.

```sh
python3 experiments/federation-load/catalog_load.py --profile scale --runner codex-cloud \
  --tiers 256,1024,1536,2048,4096 --continue-after-breach --out /tmp/catalog-scale

python3 experiments/federation-load/catalog_load.py --profile scale --runner codex-cloud \
  --tiers 1568,1584,1600 --seconds 4 --browser-runs 1 --continue-after-breach \
  --out /tmp/catalog-publication-bracket

python3 experiments/federation-load/postgres_load.py \
  --tiers 16384,65536,262144,524288 --clients 1,4,16,32 --seconds 6 \
  --out /tmp/seikika-postgres-capacity

python3 experiments/federation-load/postgres_load.py --tiers 65536 \
  --clients 32,64,96 --seconds 6 --snapshot-runs 1 --jsonb-boundary \
  --out /tmp/seikika-postgres-boundaries
```

Use the preserved `catalog-smoke.json` with `--reference` only when the
[harness compatibility conditions](../../experiments/federation-load/CATALOG.md#compare-and-retain-results)
match. When changing runner class, tools, fixture or viewport, generate a local
control and candidate under identical conditions. The evidence summaries record
tool versions, runner limits and the release binary digest.

## Independent work for a future initiative

| Workstream | First experiment | Evidence that earns another iteration |
| --- | --- | --- |
| **Static and live delivery** | Compare the existing static Astro and authenticated live views using the same public-visible fixture, route and sort/group state. Run cold and warm visits on a shaped link. Add a projected first view with deep detail on demand as a control. | Bytes by resource and cache status, grid readiness, Lighthouse, input latency, parse/group CPU, main-thread blocking and UI parity. A large combined report should have a useful first view before the long tail of details arrives. |
| **Browser sync and local queries** | Reuse the projected dataset in PowerSync and Electric. Hold the browser grouping/search implementation constant first. Then compare the existing Vue JS path to a worker using a local query engine on the same hydrated scope. | Cold bootstrap, post-bootstrap bytes, resume after eviction or a slow connection, local group/filter latency and memory, transfer savings under repeat visits, origin requests/CPU, sync service/storage usage and an exact row/count check. |
| **Portal federation transport** | Replay Primary → Division → Root and Peer → Root from the bracket fixture. Compare whole publications to a versioned manifest with bounded source chunks or replayable deltas. Keep the existing report endpoint as the control. | Per-hop initial and changed bytes, 304 rate, retry and resume behavior, propagation lag, backfill, source withdrawal, authorization parity, and a complete correctly grouped view above the current 16 MiB boundary. |
| **Server snapshot and write amplification** | Use the native PostgreSQL suite as a lower-bound reference and instrument Seikika snapshot acquisition, derivation, authorization and publication on the same mutation workload. Compare full rebuild with changed-input or changed-projection work. | Per-stage time, rows and bytes scanned, projection rows changed per input, WAL/slot lag, warm and cold reads, and targeted small-kind p95 alongside a heavier query. |
| **Authorization and cache lifecycle** | Establish the shared projection and test fixtures before private persistence. Exercise an authorized user, a distinct audience, a source withdrawal, a field or role downgrade, a delayed delta, logout, account switching, clock/lease expiry, and an offline or second tab. | Canonical results match server visibility. No newly ineligible data appears in authorized responses or reappears after invalidation. Record what stays locally available while disconnected and test session recovery and failure modes explicitly. |

Use independent branches or worktrees for those sessions. Share the fixture
seed, row/field dimensions, projection shape and permission scenarios. Keep
results in separate output directories. If an experiment revises a metric,
retain the old control and document the new measurement. Put each run's
conclusion, tested revision, runtime and artifact index in its own research
log entry. Use the existing benchmark-authoring guidance before turning an
exploration into a scored comparison.
[Benchmark authoring guidance](../design/benchmark-authoring.md)

## Scope decisions still open

- Decide whether the first product improvement is a smaller initial response,
  a persistent revisit cache, faster cross-source grouping, or shorter
  federation propagation. Compare one of these against an unchanged control
  before combining them.
- Agree which material can be available offline and what the server does when
  source or user permissions change. The initial read projection can be
  public or use a narrow authorized scope.
- Test both common scopes and high membership fan-out. Choose physical
  projection tables and cache boundaries only after measuring their effect
  on WAL, row duplication, concurrent clients and refresh time.
- Keep the existing report and detail APIs available to the control and
  fallback paths. Evaluate data-plane changes independently of action
  execution and browser mutation support.

## Archive contents

The checkout carries the harness source, Markdown and diagram, exact compact
result files, and the per-source URL and digest index. The full workspace
bundle adds the original oha JSON, Lighthouse JSON and HTML, PostgreSQL
logs, pgbench transaction logs, captured vendor documents and a repository
overlay of these deliverables. Keep the bundle with the experiment record
when leaving the workspace. The [preserved evidence index](../../experiments/federation-load/evidence/2026-12-08/README.md)
describes the archive layout and which controls must stay with the runs.
