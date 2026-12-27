# Daily-use Round 5 — operator integrations & recovery (operator SDLC)

Reported, not scored. Pre-registered before any run (this file committed first). Build of record:
Seikika PR 833 head (commit recorded with every result; version string reads `seikika 0.19.0`, the
commit is authoritative). Fair A/B on the Round-3 setup (real Backstage 1.58.0 with OIDC + per-user
policy; Seikika files portal via `builtin:git-files`), identical catalog. Each product used per its own
documentation and a normal operator setup.

## Already measured elsewhere — cross-referenced, not repeated

- **Upgrade mechanics (Seikika):** `upgrade-exec.py` (0.17.0 → fixed, ~2.6–2.9 s downtime, in-place
  schema migration, policy-approval guard). **Rollback mechanics (Seikika):** `rollback-exec.py`
  (restore-from-backup, ~1.2 s, schema reverts). **Backup/restore:** `backup.py`. **Deployment / Helm /
  k8s:** the deployment thread (PR 934/942). **Sign-in + permission mechanism:** the permissions thread.
- So this round does **not** re-measure those mechanics. It measures the **operator loop and lived
  experience** of three tasks, layered on the known mechanics, and hunts for **Backstage wins**.

## Task 1 — add an integration the portal does not have (the genuinely uncovered task)

As the operator, add one new tool integration that surfaces data on entities, using each product's own
documentation, then verify the integration's data appears on an entity.

- **Fair shared integration (fixed now):** add a **second catalog source** (a new git location/repo of
  catalog files) so a new component appears in the portal — an integration both products support via
  their normal path, executable offline.
  - *Backstage:* add a `catalog.locations` entry (or a catalog backend module) in app-config →
    restart/refresh → the new entity appears.
  - *Seikika:* add a connector / location entry to `seikika.yaml` → `validate` → restart → the new
    entity appears.
- **Graded truth (fixed now):** before = the new component is absent (404) on both; after = it is
  present with correct owner/system on both; existing entities unchanged.
- **Measured:** did the integration verifiably take effect (correctness); loop steps / time / rebuild
  cost (effort); experience (a safe preview? a clear confirmation? discoverability of available
  integrations). **Candidate Backstage win (H1): plugin/integration ecosystem breadth** — many
  off-the-shelf Backstage plugins vs Seikika's connector set.

## Task 2 — upgrade a version (operator loop, mechanics already known)

As the operator, perform a version upgrade and confirm the portal and catalog survive.

- *Seikika:* stop → start the newer binary on the same DB (mechanics from `upgrade-exec.py`); note the
  policy-approval restart friction on 0.20.0 (`SEIKIKA_REPLACES_POLICY`), removed by after-0.20.0 patch
  0010.
- *Backstage:* `yarn backstage-cli versions:bump` (or a pinned bump) → `yarn install` → `yarn
  build:backend` → re-extract bundle → restart.
- **Graded truth:** after = both serve the same catalog as before; no entity lost.
- **Measured:** loop steps / time / rebuild cost / downtime; breakage encountered. Not re-measuring the
  already-published Seikika downtime numbers — the **new** output is the side-by-side operator loop.
  **Candidate Backstage consideration (H2):** Backstage's `versions:bump` is a single guided command;
  Seikika has no code build but carries the policy-approval restart.

## Task 3 — recover from a bad change (operator loop, rollback mechanics already known)

As the operator, push a bad change, detect it, and revert it.

- **Fixed bad change (same on both):** an operator edits a catalog source so one component becomes
  invalid / is wrongly removed, or (Seikika) deploys a bad access-policy change. Detect, then revert to
  the last good state.
- *Seikika:* revert the source/policy edit → restart (files reconcile; keep-last-good surfaces the fault
  via `connectors[].failed_reads`); or restore-from-backup (`rollback-exec.py` mechanics).
- *Backstage:* revert the source edit → refresh; or redeploy the prior bundle.
- **Graded truth:** after revert = the catalog returns to the pre-change good state on both.
- **Measured:** time-to-detect, steps-to-revert, whether the product pointed at the bad change; data
  loss. **Candidate Backstage consideration:** Backstage's git-backed config + catalog makes "revert the
  commit" natural; Seikika's declarative restart + keep-last-good is the counterpart.

## Pre-registered hypotheses (published whichever way they fall)

- **H1 (expect a Backstage edge):** adding an integration is easier/broader on Backstage because of its
  plugin ecosystem; Seikika needs a matching connector to exist.
- **H2:** Seikika's upgrade/recover loops are shorter (no code build) but carry the 0.20.0
  policy-approval restart; Backstage's `versions:bump` is a single guided command but needs a rebuild.
- **H3:** reverting a bad change is cleaner where config+catalog are git-backed (both are, via files).

## Setup and scoring, fixed before the run

- Fair, normal setup per product, each used per **its own** documentation; identical catalog; the
  Round-3 live Backstage and Seikika files portal.
- Correctness graded against `/tmp/bc/r3/org.json` and the fixed truths above — the grader never trusts
  a product to describe itself.
- Record the **commit** with every result. Effort = loop steps / time / rebuild cost; experience =
  narrative notes. No medians-within-10% gate; reported lived experience, not a scored factor.
- Reported-not-scored: does **not** move `.seikika/comparisons/` or the ratchet.
