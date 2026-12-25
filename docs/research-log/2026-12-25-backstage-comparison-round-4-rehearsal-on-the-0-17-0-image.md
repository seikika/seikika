---
date: 2026-12-25
---

# Backstage comparison round 4 rehearsal on the 0.17.0 image

Reran [experiments/backstage-compare](../../experiments/backstage-compare/README.md) end to end to
prepare the Seikika 0.18 scored round and to retest two areas round 3 left open. The run is a
rehearsal: Seikika 0.18 is not published (PR 815 "Version Packages" is open and bumps 0.17.0 to
0.18.0; PR 818, which reorganizes the Backstage scorecards into cumulative levels, has since merged
and this branch is synced onto it), so round 4 measures the
shipped 0.17.0 image against the current Backstage release and the same two commands rerun it
against 0.18 the day it lands.

## What was run

- Arms: `seikika-local:0.17.0` (built locally, below), OpenFGA v1.22.1; Backstage v1.58.0 from
  `@backstage/create-app` 0.9.5 on Node 24.24.0. Harness at `c5e2ca9b`. One 4-vCPU VM, kernel
  6.18, one Postgres 16, oha 1.10.0, osv-scanner 2.2.4.
- `prepare.sh` (new) fetched the release archives (verified against `sha256.sum`), built the image,
  extracted OpenFGA from it, fetched the tools and Node, built the Backstage production install, and
  started a private Postgres. `run.sh` (rewritten) ran perf, instances, surface, footprint, sandbox
  and upgrade; `snapshot.py` wrote `.seikika/comparisons/{seikika,backstage}.yaml`.
- Three reps per arm (not five), so the medians are indicative, not the scored figures.

## Verified hands-on

- **Factor verdict unchanged.** Seikika ahead on performance, footprint, security, supply chain,
  change safety, org fit, agent surface and extensibility; behind on capabilities. Cached medians at
  10k: `getRps` 12,251 vs 2,329, `listRps` 2,548 vs 196, `rssLoadedMb` 183 vs 790,
  `catalogReadableS` 2.58 vs 44.78.
- **Cold reads are a loss (new).** `measure.py once_each`/`uncached` empties the per-snapshot
  decision cache between turns and fetches each URL once with the same curl client on both arms. At
  10k: `getUncachedRps` 1,323 vs 2,609, `listUncachedRps` 13.1 vs 498.2 (p95 1,452 ms vs 63 ms).
  Seikika pays full OpenFGA authorization on the first touch of each decision after a catalog
  change; Backstage's template policy is `allow-all`. Published as a loss; not a scored rule yet.
- **Two instances on one database (new).** Both serve; the second instance is readable within about
  0.07 s. After `kill -9`, the survivor keeps serving and reflects a catalog change in 0.65 s
  (Seikika) vs 13.5 s (Backstage). One VM, so not a true multi-host test.
- **Credential isolation passes on the image (round 3 reopen condition).** `sandbox.py` (new) built
  an operator image with two hostile Perl connectors and planted a PAT, the database password and
  each connector's token as `CANARY-*` secrets. Inside the server's confinement both connectors
  leaked nothing, opened no sibling's `/proc` memory, could write no file, and every OpenFGA port
  they found returned 401 without the per-start key. The same probe run outside the Landlock domain
  (control) leaked five secrets and opened four binaries. So `extensionCredentialIsolated` is now
  true for Seikika; security moves to 3 / 5 / 0. Caveat: the image default is
  `SEIKIKA_CONNECTOR_CONFINEMENT=best-effort`, which needs a Landlock-capable kernel (Linux ≥ 5.13);
  on an older or sandboxed host the pass does not hold and `=required` must be set.
- **Supply chain on the image.** install 225 MB vs 668; third-party packages 1,301 vs 2,848; known
  vulnerabilities 17 (one high) vs 80 (58 high). The one high is the OpenFGA 1.22.1 binary
  (GO-2026-7047, GHSA-637h-v79h-mvqf, 7.1); Seikika still fails its own `== 0` bar. Numbers rose
  from round 3 because the whole image is measured, not an early release archive.
- **Capabilities.** Still behind on docs search, docs, software templates, API docs, Kubernetes,
  notifications and community. Corrected the stale `capTemplates` evidence: self-service actions
  (M5) are built and federated, but they run commands on connectors rather than scaffold a new
  component, so software templates remain a loss.
- `python3 scripts/check-yaml.py --write` and `vale` on the design doc both pass.

## Blocked / worked around

- GitHub GraphQL is blocked in cloud sessions, so `gh release download` fails; `prepare.sh` fetches
  release assets over the public `https://github.com/.../releases/download/...` URLs with curl and
  lists assets with REST `gh api`.
- `docker pull ghcr.io/seikika/seikika` is blocked (the package registry host is denied), so the
  image is built from the release tag's own Dockerfile over the release archives. The Debian mirror
  is also blocked inside the build, so the base is `buildpack-deps:bookworm-scm` (has curl, git and
  perl, no `apt`) instead of `debian:bookworm-slim` plus `apt`. The release binaries and the OpenFGA
  version are unchanged; only the base-layer provenance differs, which no measure here depends on.
- `mise` and `vale` were not installed; installed the pinned yamark 0.6.1 wheel and vale 3.32.0 to
  run the format and writing checks locally.

## Not done

- The scored round on Seikika 0.18 (waiting on PR 815 to publish). No scorecard rules were added for
  the cold-read or multi-instance measures; that needs fixtures, a decision id and meta-scoring, and
  build on PR 818's merged scorecard reorganization (this branch is synced onto it).
