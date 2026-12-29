---
date: 2026-12-27
---

# Daily-use Round 5 — operator integrations & recovery (operator SDLC)

Reported, not scored. Pre-registration: `experiments/backstage-compare/DAILYUSE-ROUND5.md` (committed
before any run). Build of record: Seikika PR 833 head **commit `d8ca5f3a`** (version string reads
`seikika 0.19.0`; the commit is authoritative) vs the Round-3 Backstage 1.58.0, identical catalog.
Upgrade / rollback / backup mechanics were already measured (the lifecycle tracks + the deployment and
production threads); this round reports the **operator loop and experience**, not those numbers again.

## Task 1 — add an integration the portal does not have (run + verified firsthand)

Added a **second catalog source** (a new git repo `/tmp/bc/r3/repos2` holding `tooling-svc-1`, owner
`group:platform`, system `core`) on both products, each via its own documentation. Evidence:
`/mnt/project-files/backstage-effort/lifecycle/round4/t1-round5-add-integration.json`.

| | Loop | Result |
|---|---|---|
| **Seikika** | edit `seikika.yaml` (add a second `builtin:git-files` connector, root `repos2`) → `seikika validate` (0 errors) → restart → **stall** `readyz 503 policy-not-approved` → restart with `SEIKIKA_REPLACES_POLICY=<active hash from WARN>` | `tooling-svc-1` visible, correct owner/system; count 9→10; existing entities unchanged. **No code build.** |
| **Backstage** | edit `app-config.production.yaml` (add a `catalog.locations` file entry) → restart the backend | `tooling-svc-1` visible, correct owner/system; count 9→10. **No code build** (config only). |

- **Verdict — a tie on adding a catalog source.** Both add a source through config + a restart, with no
  code build. Seikika's only extra cost is the **manifest-change policy-approval restart**: on 0.20.0
  the guard fires even for *adding a connector* (not just an access-model change), so the operator must
  copy the active policy hash from a `WARN` and restart with `SEIKIKA_REPLACES_POLICY`. (Known; the
  after-0.20.0 patch 0010 makes a changed manifest/access model go live on one restart,
  `SEIKIKA_POLICY_CHANGES=approved` to keep the old rule.)
- **H1 (ecosystem breadth) — scoped honestly.** For a *catalog source* the two are equal. The Backstage
  edge is on **tool-plugin breadth** (Kubernetes, SonarQube, PagerDuty, … — a larger off-the-shelf
  marketplace). I did **not** run a tool-plugin A/B (those need real services), so H1 is stated as a
  qualitative, known difference, not a measured result here.
- *(Operator note, not a product fault: after `yarn build:backend` the Backstage bundle must be
  extracted from the repo root — `tar xzf packages/backend/dist/bundle.tar.gz --exclude=package.json` —
  or `node packages/backend` can't find `dist/index.cjs.js`.)*

## Task 2 — upgrade a version (operator loop; mechanics already measured)

Not re-measured — the Seikika mechanics are in `upgrade-exec.py`
([log](./2026-12-26-seikika-in-place-upgrade-execution.md)). The **operator loop** side by side:

| | Upgrade loop | Downtime / cost |
|---|---|---|
| **Seikika** | stop old → start the newer binary on the **same** DB (in-place schema migration runs on start) | single-instance downtime ~2.6–2.9 s; released 0.17.0→fixed and 0.19.0→fixed both come ready **naively** (no flag). Going **back** (downgrade) or replaying a replaced policy needs `SEIKIKA_REPLACES_POLICY`. No code build. |
| **Backstage** | `yarn backstage-cli versions:bump` → `yarn install` → `yarn build:backend` → re-extract the bundle → restart | a guided single bump command, but a full dependency install + backend **build** + bundle extract each release. |

Operator read: Seikika's upgrade is a binary swap + automatic in-place migration (no build); Backstage's
`versions:bump` is one guided command but carries a rebuild. Seikika's rough edge is the policy-approval
flag on a rollback/replay (removed after 0.20.0 by patch 0010). Neither lost catalog data in the
measured runs.

## Task 3 — recover from a bad change (operator loop; mechanics already measured)

Not re-run — two recovery paths, both already demonstrated this effort:

- **Bad catalog change (a source file breaks).** On 0.20.0 Seikika **keeps the last-good entity** and
  surfaces the fault to operators via `connectors[].failed_reads` + a server `WARN` (verified firsthand
  in Round 4 Task 2, commit `d8ca5f3a`); reverting the file **reconciles within ~5 s** (git-files).
  Backstage's counterpart: revert the catalog file → the file processor re-reads on its interval; a
  broken entity shows a processing error / orphan then clears. Both recover by reverting the source;
  Seikika additionally keeps serving the last-good value while broken.
- **Bad config/policy change.** Seikika recovers by **restore-from-backup** (~1.2 s, schema reverts;
  `rollback-exec.py`, [log](./2026-12-26-seikika-rollback-restore-from-backup.md)); an in-place
  downgrade needs `SEIKIKA_REPLACES_POLICY`. Backstage recovers by redeploying the prior bundle. Both
  config/catalog are git-backed, so "revert the commit" is the natural first move on each (H3).

## Verdict

- **T1:** adding a catalog source is a **tie** (config + restart, no rebuild on either); Seikika's extra
  cost is the 0.20.0 policy-approval restart. The Backstage ecosystem-breadth edge (H1) is real for
  **tool plugins**, not catalog sources, and is stated qualitatively (not measured here).
- **T2/T3:** Seikika's upgrade/recover loops need no code build (vs Backstage's rebuild) but carry the
  policy-approval flag on rollback/replay; Backstage's `versions:bump` is a single guided command. No
  data loss on either in the measured runs. Mechanics cross-referenced from the lifecycle tracks, not
  re-measured.

Reported, not scored. Does not move `.seikika/comparisons/` or the ratchet. Commit recorded with every
result.
