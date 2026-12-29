---
date: 2026-12-27
---

# Daily-use Round 4 — the platform team's month (operator SDLC)

Reported, not scored. Pre-registration: `experiments/backstage-compare/DAILYUSE-ROUND4.md` (committed
before any run). Fair A/B on the Round-3 setup: a real Backstage (OIDC + owner-only
`catalog.entity.read`, file locations, `processingInterval` 10s) and Seikika (dev mode, the
`builtin:scim` ingest connector) on the identical catalog. Everyday *reading* ties (Rounds 1–3), so
this round takes the two operator tasks no thread had measured as a lived A/B, and hunts for tasks
where **Backstage wins**.

Already measured elsewhere, not repeated: setup / first integration / catalog import (setup &
migration threads), deployment (deployment thread), upgrade / rollback / backup (this thread + the
production thread), the sign-in / permission mechanism (permissions thread).

## Task 2 — why is a catalog entry missing or stale?

> **Superseded — read the "Build correction + firsthand confirmation on 0.20.0" section below for the
> final verdict.** The first pass and the first fair re-run (kept here as recorded) reported a Seikika
> "silent drop"; that was two stacked test errors (a 0.19.0 binary plus a file-truncating edit script)
> and is **withdrawn**. On 0.20.0 (commit `d8ca5f3a`) neither scenario is a Backstage win.

**First pass (SCIM, as recorded): on both scenarios Backstage appeared to give a clearer diagnosis.**
Evidence: `/mnt/project-files/backstage-effort/lifecycle/round4/t2-missing-stale.json`.

### Scenario 1 — an invalid record (the required `owner` is dropped)

Same defect on both: `platform-svc-2` loses its required owner.

| | Result |
|---|---|
| **Backstage** | Within 10s the entity's `status.items` carries `level: error`: *"Instance does not have required property 'owner'"* (BuiltinKindsEntityProcessor). The entity stays visible with the error attached — the operator reads the cause on the entity itself. |
| **Seikika** | The ingest returns `accepted:26` (success). The entity is **silently dropped** — a bare `404 no entity`, no reason. `/v1/connectors` is admin-gated (403) and this portal's admin (`group:g0`) is absent, so no operator diagnostic is reachable on the available surfaces. |

**Backstage wins the diagnosis experience** (hypothesis H1 confirmed): it names the offending property
on the entity; Seikika gives no operator-facing pointer here. Caveats: I did **not** test `seikika
explain` or a connector-status surface with an operator PAT and a reachable admin — those could surface
more, so the claim is scoped to the surfaces available in this portal. Inverse worth noting: Seikika's
`lifecycle` is an **enum**, so an invalid lifecycle *is* caught by Seikika and not by Backstage (whose
lifecycle is free-form) — a Seikika validation strength.

### Scenario 2 — the source stops providing the entry (stale)

`platform-svc-3`'s source is removed (file moved away / record omitted from the feed).

| | Result |
|---|---|
| **Backstage** | The entity lingers ~20s marked `backstage.io/orphan: true` (a visible stale signal), then is removed (`404`) by ~30s. |
| **Seikika** | Re-ingesting the full feed **minus** the record returns `accepted:25` but does **not** remove the entity — it persists with the same snapshot hash (stale). |

**Backstage edge in this setup:** it orphans then removes a dropped entity; the SCIM-fed Seikika leaves
it stale with no signal. Important caveat: this is the `builtin:scim` connector's **incremental /
upsert** model (SCIM deletion is an explicit operation), **not** Seikika's catalog model in general — a
directory-reconciling connector (`git-files`, which reads the whole directory each cycle) would remove
an entity whose source file is gone. The claim is scoped to the SCIM ingest arm used here.

### Frictions filed (to the production-grade thread)

1. An ingested entity dropped by a map/validation failure vanishes silently — the ingest response says
   `accepted:N` and no operator-facing surface explains the drop. Report the drop and its cause (at the
   ingest response and/or an operator status/explain surface).
2. With the SCIM ingest connector, a record that stops being sent leaves a stale entity with an
   unchanged snapshot and no staleness marker. Surface a last-seen / stale indicator, or document that
   SCIM deletion is explicit.

### Fair re-run — Seikika reads catalog files, operator signed in as admin

The first pass (above) used Seikika's SCIM ingest and a portal whose admin group was empty — not what a
real platform team runs. Repeated on the setup a platform team would have: `seikika init --from-catalog
<repos> --org-from org --admin group:default/platform`, so the `builtin:git-files` connector reads the
**same catalog-info.yaml files** Backstage reads, and the operator signs in as a platform-team member
(an **admin**, who reaches `/v1/ops/derived` and `/v1/views/ops`). The first result is kept as recorded;
this refines it. Evidence: `/mnt/project-files/backstage-effort/lifecycle/round4/t2-fair-files-admin.json`.

| Scenario | Backstage | Seikika (files + admin) |
|---|---|---|
| **1. invalid record** (dropped required `owner`) | `level: error` on the entity within 10s, visible to all | entity still **silently dropped** (count 9→8, 404) — as **admin**, `/v1/views/ops` shows `diagnostics:[]`, `/v1/ops/derived` has no problems file, and the server log has no warning |
| **2. stale** (source file removed) | `orphan: true` ~20s, then removed ~30s | git-files **reconciles**: removed within 5s, restored when the file returns |

**Build correction + firsthand confirmation on 0.20.0 (commit `d8ca5f3a`, PR 833 head).**
Two things were wrong in the fair re-run above, both now fixed:

1. *Wrong binary + wrong surface.* That run used the `0.19.0` build (ndkull @ `7098df93`) and looked at
   `diagnostics`/`orphans` instead of `connectors[].failed_reads`. The keep-last-good fix landed at
   `0e88c242` in PR 833 (**0.20.0**), so a 0.19.0 binary cannot show it, and the diagnostic surface is
   `connectors[].failed_reads`, not `diagnostics`.
2. *Buggy test harness.* My edit script was `open(p,'w').write(''.join(l for l in open(p) ...))`, which
   truncates the file to empty **before** the read — so every "removed owner" run actually wrote an
   **empty** file. An empty catalog file declares nothing (it is not a *broken* declaration), so it is
   correctly dropped on every version. That artifact, not a real gap, produced the "silent drop, no
   diagnostic" reading.

I rebuilt PR 833 head (`d8ca5f3a`, verified `git rev-parse`; the git-files binary contains the string
`"stays until it is repaired"`), served the files portal on a fresh DB as the email admin, and repeated
Scenario 1 with a **correct** edit. On `d8ca5f3a` the fix works for **both** failure modes:

| Defect injected (file kept, previously good) | Entity | `connectors[].failed_reads` | Server log |
|---|---|---|---|
| Invalid YAML (parse-broken, control chars) | **stays (200)** | populated — `status: partial`, *"not valid YAML …"* | `WARN … not valid YAML …; what it declared before stays until it is repaired` |
| Readable but invalid (`spec.owner` removed) | **stays (200)** | populated — `status: partial`, *"Component \"platform-svc-2\" has no spec.owner"* | `WARN … has no spec.owner; what it declared before stays until it is repaired` |

So the earlier "silent drop" claim is withdrawn as a test artifact. Per the connector code
(`crates/seikika-connector-git-files/src/backstage.rs`), keep-last-good fires when a file is classified
*broken* (unreadable, or a readable file that fails a required-field check); a file that declares
**nothing** (empty) is a legitimate "I declare nothing" and is dropped — Backstage would also drop an
entity whose file became empty. Repro artifacts: `/mnt/project-files/backstage-effort/missing-field/`.

Refined verdict:
- **Scenario 1 — no 0.20.0 gap.** On the release the comparison targets (0.20.0, PR 833), a broken *or*
  invalid catalog file keeps the last-good entity and reports the file + component + reason to operators
  (server `WARN` + `connectors[].failed_reads`). Fair framing vs Backstage: Backstage shows the error on
  the entity to *everyone* (including non-operators); Seikika keeps the entity serving and surfaces the
  fault to *operators*. Different philosophies, not a Seikika deficiency. The keep-last-good is **new in
  0.20.0**; published 0.19.0 lacks it (the fix is PR 833 code, absent from the 0.19.0 release).
- **Scenario 2 — resolves in Seikika's favour on the fair setup.** The earlier SCIM staleness was a
  connector-choice artifact (the production thread agreed); the directory-reconciling git-files
  connector removes a dropped entity within ~5s (faster than Backstage's orphan-then-remove) and
  restores it when the file returns.

**Lesson (recorded):** confirm the build contains the code *and* sanity-check the test harness before
asserting a fault. Two independent mistakes (old binary, file-truncating edit) stacked into a false
"genuine gap." Record the commit with every result (now standing practice).

## Task 1 — change who may see something (commit `d8ca5f3a`)

Grant a **new on-call group** read access to every service's restricted details (baseline owner-only),
then verify for a non-owner. On-call member = `edsger` (payments, a non-owner of platform services);
controls = `ada` (owner/admin, must stay unchanged) and `ken` (identity, unrelated, must stay denied).
The gated detail field is `apiSuppliers`. Evidence:
`/mnt/project-files/backstage-effort/lifecycle/round4/t1-change-access.json`.

**Seikika — run and verified firsthand.** Seikika gates detail *fields* by **facet** on a fixed ladder
(`public` → `view`/`owner` → `operator` → `none`); `apiSuppliers` is `facet: operator` = **portal
admins only**. Operator loop: edit `org.yaml` (add the on-call group + `edsger`) and `seikika.yaml`
(one tuple) → `seikika validate` (0 errors, <1s) → restart. The restart **stalled at `readyz` 503**
with `WARN … permission publication waiting for an authorized predecessor … restart with
SEIKIKA_REPLACES_POLICY set to active_policy`; a second restart with `SEIKIKA_REPLACES_POLICY=<active
hash from the WARN>` came up `200`. After it, `edsger` saw `apiSuppliers`, `ada` unchanged, `ken` still
redacted — graded truth met.

- **Granularity cost (verified).** The facet ladder has **no level for a custom group** — the only
  native way to give the on-call group operator-facet fields is to make them **portal admin**. That
  over-grants: `edsger` (on-call → admin) then also reaches `/v1/views/ops` (200) and `/v1/connectors`
  (200) — full operator surfaces, not just the detail field (`ken` stays 403 there).
- **Friction.** On 0.20.0 a changed access model does not go live on one restart; the operator must
  copy the active policy hash from a `WARN` and restart with `SEIKIKA_REPLACES_POLICY`. (Already known;
  the after-0.20.0 patch 0010 makes a changed access model go live on restart, `SEIKIKA_POLICY_CHANGES=
  approved` to keep the old rule.)

**Backstage — edit + build verified; full OIDC sign-in verification not run.** Backstage gates the
*whole entity* read via a code permission policy (`OwnerReadPolicy`, `catalogConditions.isEntityOwner`).
Operator loop: edit `permissionPolicy.ts` so that `ownershipEntityRefs.includes('group:default/oncall')`
returns `ALLOW` on the `catalog-entity` read permission, else fall back to owner-only → `yarn
build:backend` (**14 s** warm, regenerates `bundle.tar.gz`) → extract the bundle + restart → sign in as
`edsger`. The on-call group + membership is already visible to Backstage because its production config
reads the **same** `org.yaml`. The grant is **read-only and targeted** — it allows exactly
`catalog-entity` read for the group, no write/refresh/other power. I verified the edit compiles and the
bundle rebuilds; I did **not** execute the OIDC sign-in verification for this arm (the Seikika arm is
fully runtime-verified; the Backstage grant is confirmed by code).

### Verdict

- **H2 (Seikika loop shorter) — holds, with a caveat.** Seikika edits declarative YAML and restarts, no
  code build; Backstage needs a TS edit + a 14 s backend build + bundle extract + restart. But Seikika's
  edge is eroded by the 0.20.0 policy-approval restart (two restarts + a hash copy) until patch 0010.
- **H3 (a Backstage edge on grant granularity) — confirmed.** For "give a custom group *read-only*
  access to restricted detail," Backstage grants exactly the read permission; Seikika's fixed facet
  ladder forces **portal admin**, an over-grant of write/refresh/ops access. **This is a genuine
  Backstage win.**
- **Counterpoint (fair).** Seikika gates individual *fields* by facet — finer than Backstage's
  whole-entity read gate. The two products are granular on **different axes**: Backstage per-permission
  and per-group; Seikika per-field. Neither dominates; for *this* task (a custom read-only group on
  detail fields) Backstage is cleaner.

### Rerun on PR 973 (commit `2675b1a6`) — the gap is closed, both sides verified

The sign-in/permissions thread shipped **PR 973** (`authz.readers`: named groups may read a restricted
field or scorecard part **without** becoming administrators). Reran Task 1 on it with Backstage's full
OIDC sign-in executed. Evidence:
`/mnt/project-files/backstage-effort/lifecycle/round4/t1-rerun-pr973.json`.

- **Seikika (PR 973, verified firsthand).** Config `authz.readers: [{groups:[group:default/oncall],
  fields:{Component:[apiSuppliers]}}]`; `validate` clean. The on-call member `edsger` reads
  `apiSuppliers` but gets **403 on `/v1/views/ops`, `/v1/connectors`, and refresh**, with no other field
  leaked — **exactly the granted field, nothing more**. `ada` (admin) unchanged; `ken` (unrelated) still
  redacted. Declaratively read-scoped; `validate` refuses bad grants. The Round-4 admin over-grant is
  gone.
- **Backstage (full OIDC sign-in executed).** `edsger` (on-call) reads **all 9**; `ada` (owner, not
  on-call) only her **3**; `mallory` (outsider) denied. **"Exactly read" caveat:** the grant must be
  scoped to the read permission **by name** — the naive `isResourcePermission(request.permission,
  'catalog-entity')` matches every catalog-entity permission (read **and** refresh/delete), silently
  granting write. I caught that and re-scoped to `request.permission.name === 'catalog.entity.read'`.

**Updated verdict:** PR 973 **closes** the Round-4 Task-1 gap — both now grant a custom group exactly
read. Seikika's `authz.readers` is **declaratively** read-scoped (it cannot name a write or a refresh, and `validate` checks it); Backstage's code policy can express the same but the operator must scope to the read
permission by name or it leaks write/refresh. Seikika no longer falls short here, and is arguably
**safer** on this axis.

Reported, not scored.
