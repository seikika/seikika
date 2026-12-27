---
date: 2026-12-25
---

# Backstage comparison on the effort-branch build

Ran [experiments/backstage-compare](../../experiments/backstage-compare/README.md) against a release
build of the effort branch, to check before 0.18 ships whether the two round-4 losses close. This is
an **effort-branch build, not a release**, so it does not move the scored
[`.seikika/comparisons/*.yaml`](../../.seikika/comparisons) (the methodology reserves that for the
first run against a published 0.18); the write-up lives here and in
[RESULTS.md](../../experiments/backstage-compare/RESULTS.md).

## What was run

- Seikika arm: effort branch `claude/project-thread-yg2tk3` @ **15f5f8d0**, `cargo build --release`
  (`seikika 0.18.0`), OpenFGA v1.22.1. Includes PR #841 (snapshot-tuple authorization), PR #845
  (notifications), setup round 3, `serve --detach`.
- Backstage arm: the same round-4 production install — `@backstage/create-app` 0.9.5, v1.58.0, Node
  24.24.0, Postgres 16, with the scaffolder/techdocs/search/permission/auth plugin databases.
- One 4-vCPU VM, oha 1.10.0 at 16 connections. Binary-based factors only (perf, cold reads, two
  instances, security and MCP probes). Medians of 3 runs per arm at 1k and 10k (the scored round
  uses 5). Raw JSON mirrored to the project Library under `backstage-effort/results-effort-15f5f8d0/`.

## Results (10k, medians)

| Factor | Seikika (effort) | Backstage | Note |
|---|---|---|---|
| readyS / catalogReadableS | 0.99 / 2.86 | 3.96 / 38.89 | ahead |
| warm get rps / p95ms | 40,293 / 0.59 | 2,714 / 9.02 | ahead |
| warm list rps / p95ms | 2,777 / 9.29 | 235 / 107.49 | ahead |
| **cold get rps / p95ms** | **22,632 / 0.78** | 3,253 / 7.75 | ahead (round 4: ~2,009 / 13.2, behind) |
| **cold list rps / p95ms** | **933 / 21.77** | 609 / 59.97 | ahead (round 4: ~17 / 1123, behind) |
| rssLoadedMb | 210 | 793 | ahead |
| multi-instance serves / survivorChangeS | yes / 0.68 | yes / 11.88 | parity serving, ahead on survivor |
| security refusals (4) | all pass | all pass | parity |
| mcpToolsListBytes / getEntityBytes | 12,656 / 253 | 23,772 / 598 | ahead; 24 tools, 21 read-only |

## Findings

1. **Cold reads: loss closed.** The round-4 loss was the per-snapshot decision cache
   (`crates/seikika-api/src/decisions.rs`) paying full OpenFGA cost on the first touch of each tuple
   after a catalog change. PR #841 adds an in-process evaluator
   (`crates/seikika-authz/src/graph.rs`, `TupleGraph`) that answers checks from the snapshot's own
   derived tuples, with OpenFGA fallback for unsupported constructs. On the effort build cold reads
   are near warm and well ahead of Backstage. **#841 is on the effort branch, not on main** (verified:
   no `graph.rs`, no `SEIKIKA_AUTHZ_CHECKS` on `origin/main`), so the first published 0.18.x will
   still show the loss unless #841 lands first.
2. **Notifications: shipped.** The branch serves `/v1/notifications` (+ `/read`, `/unread`,
   `/settings`), ships the `PortalNotifications`/`PortalNotificationSettings` UI and the
   `list_notifications` MCP tool (seen live in `surface.py`), and has
   `scripts/notification-delivery-acceptance.py`. `capNotifications` flips false → true in
   `facts.yaml`, leaving `community` (4 vs 2,826 contributors) as the only capability Backstage leads.

3. **A second instance adds no read speed for Seikika here.** `instances-*-10000.json` has warm gets at
   39,361 rps on one instance and 33,651 on two, against 2,285 and 4,658 for Backstage. Everything
   shares one 4-vCPU VM, so this does not show how either scales across hosts. It is not scored.

## Needs a published release/image (not measurable here)

- Supply chain (`knownVulns`, `highVulns`, `provenancePercent`): osv.dev was blocked this session
  (HTTP 403 through the proxy), so the new `lettre`/`oci-client` dependencies are unverified. The
  round-4 high vuln was in the bundled OpenFGA binary.
- `installMb` and the connector sandbox (`extensionCredentialIsolated`) on the shipped image.
- `upgradeLinesPerRelease` / `rollbackManualStepsPerRelease` (release-to-release).

## Reproduce

```bash
git checkout 15f5f8d0 && pnpm install --frozen-lockfile \
  && pnpm --filter seikika-portal-ui build && pnpm --filter '*report*' build \
  && cargo build --release -p seikika-cli --bin seikika
. /tmp/bc/env.sh                     # round-4 work dir (Backstage install, tools, Postgres)
export SEIKIKA=$PWD/target/release/seikika OUT=/tmp/bc/results-effort
cd experiments/backstage-compare
for r in 1 2 3; do for arm in seikika backstage; do for n in 1000 10000; do
  python3 measure.py $arm /tmp/bc/catalogs/n$n $OUT/perf-$arm-$n-$r.json; done; done; done
for arm in seikika backstage; do python3 surface.py $arm /tmp/bc/catalogs/n1000 $OUT/surface-$arm.json; done
for n in 1000 10000; do for arm in seikika backstage; do python3 instances.py $arm /tmp/bc/catalogs/n$n $OUT/instances-$arm-$n.json; done; done
```
