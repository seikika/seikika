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

## Task 2 — why is a catalog entry missing or stale? (Backstage wins)

**Finding: on both scenarios Backstage gives the operator a clearer diagnosis than Seikika does in this
setup. Filed as two Seikika frictions.** Evidence:
`/mnt/project-files/backstage-effort/lifecycle/round4/t2-missing-stale.json`.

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

**Build correction (important).** My binaries were the `0.19.0` build (ndkull @ `7098df93`), and I first
looked in the wrong place (`diagnostics`/`orphans`, not `connectors[].failed_reads`). Two sibling threads
read the current code and showed that at `0e88c242` (in PR 833, i.e. **0.20.0**, not 0.19.0) the files /
backstage-mode connector **keeps the last-good entity** when its file breaks, logs a `WARN` naming the
file + component + reason, and reports the same under `connectors[].failed_reads`. On my 0.19.0 build I
confirmed none of that is present: `failed_reads` is `{}`, there is no such log line, and the entity is
dropped (9→8). So the silent drop is a **real 0.19.0 gap that 0.20.0 already fixes**, not a standing
fault. Repro artifacts for the sibling threads to confirm the delta on 833 head:
`/mnt/project-files/backstage-effort/missing-field/`.

Refined verdict:
- **Scenario 1.** On **0.19.0** the invalid entry is silently dropped with no operator diagnostic —
  Backstage is clearly better there. On **0.20.0** the fair wording is: Backstage shows the error on the
  entity to *everyone*; Seikika keeps the last-good entity and shows the file + reason to *operators*
  (log + `connectors[].failed_reads`). Not a 0.20.0 fault.
- **Scenario 2 — resolves in Seikika's favour on the fair setup.** The earlier SCIM staleness was a
  connector-choice artifact (the production thread agreed); the directory-reconciling git-files
  connector removes a dropped entity cleanly (and faster than Backstage's orphan-then-remove). Not a
  Backstage win here.

## Task 1 — change who may see something (next)

The operator loop to grant a new on-call group entity-detail access, then verify for a non-owner.
Backstage path needs a backend rebuild (edit the permission-policy module → `yarn build:backend` →
re-extract the bundle → restart); Seikika path edits the portal policy → `validate` → restart. Not yet
run (hypotheses H2/H3 pre-registered).
