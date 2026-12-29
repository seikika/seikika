# Daily-use Round 4 — the platform team's month (operator SDLC)

**Pre-registered before any run.** Reported, not scored; does not move `.seikika/comparisons/` or the
ratchet. ≤2 agents at a time, no Fable, nothing to main until 0.20.0.

Rounds 1–3 showed everyday *reading* does not separate the products (correctness and effort tie; they
separate only on the access model). This round moves to the people who **run** the portal — the
platform team's month — and deliberately hunts for tasks where **Backstage wins**, because those are
what we need to improve.

## What is already measured elsewhere (not repeated here)

| Operator task | Measured by | Where |
|---|---|---|
| First setup, catalog import, first integration | setup-ab / setup-signin-ab / migration threads | `experiments/setup-*`, migration guide |
| Deployment (Helm, Linux host, k8s) | "Rehearse every way to deploy Seikika" | PR 934/942, `experiments/deployment` |
| Upgrade a version / recover from a bad change (rollback, restore) | this thread + production thread | `upgrade-exec.py`, `rollback-exec.py`, `backup.py` |
| Sign-in / permission **mechanism** | sign-in & permissions thread | PR 842/851, `examples/backstage-permissions` |

So this round takes only the two operator tasks **no thread has measured as a lived A/B**:

## Task 1 — change who may see something

As the operator, grant a new on-call group read access to **every** service's details (today the
policy is owner-only), then verify the change took effect for a non-owner, using each product's own
documentation and a fair, normal setup (the Round-3 fair Backstage: OIDC + owner-only
`catalog.entity.read`; the Round-3 Seikika on the identical catalog).

- **Backstage path:** edit the permission-policy module to `ALLOW` `catalog.entity.read` when the user
  is a member of the on-call group; `yarn build:backend`, re-extract the bundle, restart; sign in as a
  non-owner and confirm the previously-hidden entity is now visible.
- **Seikika path:** edit the portal's access policy to grant the on-call group entity-detail access;
  `seikika validate` → deploy/restart; confirm a non-owner now sees the detail.
- **Graded truth (fixed now):** before = a non-owner (e.g. `edsger` for a `platform`-owned service) is
  denied; after = the on-call group's member sees it; owners unchanged; unrelated users still denied.
- **Measured:** did the change verifiably take effect (correctness); loop steps / time / rebuild cost
  (effort); and the operator experience (was there a safe way to preview the change first, a clear
  confirmation it applied).

## Task 2 — find out why a catalog entry is missing or stale

Inject one realistic source defect, then have the operator diagnose the **true cause** and fix it.
Two fixed scenarios (defined now, identical source change applied to both products):

1. **Missing:** one component's source file is given an invalid field value (a `lifecycle` not in the
   allowed set). Expected: the product rejects/flags that one entity; the operator must find that the
   single file is invalid and why, and fix it.
2. **Stale:** one component's source file is removed from the named source. Expected: the operator must
   find that the entity lingers from a prior ingest / was not re-provided, and reconcile it.

- **Backstage path:** the entity's `status` processing errors, the catalog "unprocessed entities" /
  location refresh surfaces.
- **Seikika path:** connector / ingest status, `seikika explain`, refresh.
- **Graded truth (fixed now):** scenario 1 cause = the invalid `lifecycle` value in that one file;
  scenario 2 cause = the source no longer provides the entity.
- **Measured:** did the operator reach the true cause (correctness); steps / time (effort); experience —
  **does the product point at the offending file and say what is wrong**, or must the operator read
  logs. This is where Backstage's mature processing-error surface may win.

## Pre-registered hypotheses (published whichever way they fall)

- **H1 (expect a Backstage edge):** on Task 2 scenario 1, Backstage surfaces the processing error on the
  entity itself; Seikika may require reading connector/ingest output. If so, file it as a friction and
  say Backstage wins the diagnosis experience.
- **H2:** on Task 1, Seikika's loop is likely shorter (declarative policy, no backend rebuild), but
  Backstage's code-based policy may express an unusual conditional rule more directly. Report both.
- **H3:** a complex conditional access rule (e.g. "this group, but only for services in system X") may
  favour Backstage's arbitrary-code policy over a declarative one — a candidate Backstage win to probe.

## Setup and scoring, fixed before the run

- Fair, normal setup per product, each used per **its own** documentation; identical catalog
  (`round3_gen.py` org); the Round-3 live Backstage (`/tmp/bc/r3/bs`) and Seikika (`:18091`).
- Correctness graded against `/tmp/bc/r3/org.json` and the fixed truths above — the grader never trusts
  a product to describe itself.
- Effort = loop steps / API calls / time; experience = narrative notes. No medians-within-10% gate;
  this is reported lived experience, not a scored factor.
