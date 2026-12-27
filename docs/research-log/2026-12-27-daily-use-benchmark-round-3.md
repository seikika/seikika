---
date: 2026-12-27
---

# Daily-use benchmark, Round 3: a fair Backstage setup, then the access / browser / change reruns

**Date:** 2026-12-27
**Who:** maintainer session (thread "Rerun the Backstage benchmarks on 0.18")
**Build of record:** Seikika effort head `939ef1b4` (0.20.0 candidate) vs Backstage 1.58.0
(`@backstage/create-app` 0.9.5), **both configured as a competent team would run them**.
**Status:** reported, not scored. Does not move `.seikika/comparisons/` or the ratchet.

## Why Round 3

A reviewer discounts a portal comparison if the rival is run in a toy configuration. Round 2 found
that the bench Backstage could not be browsed at all (guest sign-in disabled) and had no per-user
policy, so the browser and per-user-access tasks were not a fair fight. Round 3 gives Backstage a
real setup — a working OIDC sign-in, a per-user permission policy, and a scaffolder — and reruns the
access, browser and change tasks on both products against **identical data**.

Two sibling threads supplied assets: the sign-in rig from "Make setup easier than Backstage"
(frozen on branch `claude/project-thread-ztsr2z`, `experiments/setup-signin-ab`), and the GitHub
stand-in from "Run real Backstage templates in Seikika" (branch `claude/project-thread-8rwgjv`,
`examples/create-service/practice-github.mjs`).

## Setup (identical data, both products fairly configured)

- **One org model, both formats.** `round3_gen.py` emits a single org (3 teams, 12 users carrying the
  sign-in rig's OIDC emails in `spec.profile.email`; `mallory` is left out as an authenticated
  outsider; 2 systems; 9 components, 3 per team) as **both** a Backstage catalog
  (`catalog-info.yaml` per component + `org/org.yaml`) and a Seikika ingest ndjson. Backstage loaded
  9 components / 12 users / 3 groups; Seikika ingested the same 26 records.
- **Backstage with OIDC browser sign-in.** Following the frozen guide (reusing the create-app tree,
  adding `@backstage/plugin-auth-backend-module-oidc-provider`, an `auth.tsx` sign-in page, removing
  guest, an `app-config.production.yaml` with the OIDC provider, a read-only catalog token and
  PostgreSQL), a headless sign-in as a real user now completes — previously impossible.
- **Backstage per-user permission policy.** I authored and deployed an owner-only
  `catalog.entity.read` policy (`packages/backend/src/modules/permissionPolicy.ts`: a
  `PermissionPolicy` returning `createCatalogConditionalDecision(..., catalogConditions.isEntityOwner(
  { claims: user.info.ownershipEntityRefs }))` for the `catalog-entity` resource, ALLOW otherwise),
  replacing the allow-all module and setting `permission.enabled: true`.
- **Seikika** serves the same catalog with its facet-based scorecard gating (`summary: public,
  details: owner`, D15) via the portal manifest, in dev mode so the UI carries a signed-in identity.

## R2-D — browser pages, reran on both

Both products are now browsable with a real sign-in, on identical data.

- **Backstage:** signed-in `ada` reaches the component page, which shows the correct facts
  (type service, lifecycle, owner `platform`, system `core`).
- **Seikika:** signed-in `ada` reaches the entity page with the same facts, **and the per-user
  scorecard-detail gate is visible in the page** — the owner sees "1 of 1 passed" with the rule
  breakdown; an outsider (`edsger`) sees the same Bronze summary but "0 of 0 pass" with the checks
  withheld.

Verdict: **equal on rendering the correct facts to a signed-in person.** The visible difference is
that Seikika surfaces a per-field (facet) gate in the page; Backstage's gate operates at the level of
whole-entity read (next section).

## R2-A — per-user access, reran on both (now a real A/B)

With the owner-only read policy deployed, Backstage gates per user:

| Signed-in user | Backstage: components visible under "All" | Seikika |
|---|---|---|
| `ada` (platform) | **3** (only platform's; payments/identity entities denied) | sees all 9 entities + summaries; scorecard **detail** only for platform's |
| `edsger` (payments) | **3** (only payments') | mirror |

Both now enforce per-user access, so this is a fair comparison — but the **models differ**, which is
itself the finding:

- **Backstage** (the documented owner-only policy) gates **whole-entity read**: a non-owner cannot
  see that another team's service exists.
- **Seikika** (its facet model) keeps the entity and its summary visible to everyone signed in, and
  gates the **scorecard detail** to owners.

Neither is "more correct"; they are different product defaults. A like-for-like owner-only-read
policy also exists on the Seikika side (`examples/backstage-permissions`), which the scored round can
use for an identical-policy A/B.

## R2-B — change action: inconclusive against the shared stand-in (fair note)

The fairest change task both products support is opening a pull request into an existing repository
(`publish:github:pull-request` on Backstage; a connector action on Seikika), driven against the
shared Emulate GitHub stand-in (REST only, no git server needed).

- **Backstage:** the scaffolder authenticates to the stand-in and runs the template, but the PR step
  **fails at git-tree creation** — Emulate rejects the tree (`Each tree entry needs path, mode,
  type`), and a direct probe shows the stand-in's git-data API is incomplete/strict (even a
  well-formed `base_tree` call returns `Invalid base_tree`, though `POST /pulls` alone works).
- This is an **Emulate fixture fidelity gap, not a Backstage defect**, so it is **not scored against
  Backstage**. A clean cross-product PR A/B needs real GitHub or a more complete stand-in.
- **Seikika's change-action is independently proven fully offline**: `seikika test` on
  `examples/federated-actions/minimal-repo` passes **5/5** — request → approval (one of two named
  approvers, not the requester) → the file lands on `main`; plus input-validation, self-approval and
  precondition refusals, and a rejected push failing the run with the origin's message. This exercises
  the full preview → approve → execute → postcondition lifecycle with no server and no network.

Conclusion: the change-action **surface** is real and reproducible on Seikika offline; the
cross-product PR comparison against the fixture is inconclusive and should be settled on real GitHub.

## Faults / friction

- No new product faults. (Round 1's two agent-surface frictions were already fixed for after-0.20.0.)
- Harness/fixture friction: the Emulate stand-in's git-data API does not support the tree/commit flow
  that Backstage's PR action needs — noted for whoever owns the stand-in.
- Backstage build gotcha: after every `yarn build:backend`, re-run
  `tar xzf packages/backend/dist/bundle.tar.gz --exclude=package.json` before `node packages/backend`.

## Harder tasks (deterministic pass): both correct on fact, separated on access model

A deterministic pass over hard tasks on both products (graded against the org model;
`/mnt/project-files/backstage-effort/lifecycle/round3/hard-tasks.json`):

| Task | Seikika | Backstage |
|---|---|---|
| **Incident multi-hop** — owner, system, and co-services of `platform-svc-1` | correct (owner `platform`, system `core`, co-services the 5 other `core` services) | correct (same) |
| **Estate aggregation** — production components owned by `platform` | correct (1) | correct (1) |
| **Per-user visibility** — components a signed-in user can see | all 9 to every user (facet model; scorecard detail owner-gated) | only the user's 3 owned (owner-only read) |

So on factual catalog questions both products answer correctly; they **separate on the access
model**, not on correctness — Backstage's owner-only policy hides whole non-owned entities, while
Seikika keeps entities and summaries visible and gates the scorecard detail. That difference is the
Round-3 result a reviewer should take away, now that both are configured fairly.

## Role runs (lived-experience layer)

Fresh agents, two at a time (coordinator pacing, no Fable), each given one product's HTTP API, a role
task, and a per-user identity, told to answer from the API and report every call (effort) and any
friction (experience). Graded against `/tmp/bc/r3/org.json`.

| Role task | Seikika | Backstage |
|---|---|---|
| **On-call incident** — owner, system, co-services, who-to-page for `platform-svc-1` | correct; **3 calls**; no friction | correct; **3 calls**; no friction |
| **Core-system escalation sheet** (multi-hop) — every `core` component with owner, team members, deprecated flag | correct; **3 calls**; no friction | correct; **3 calls**; no friction |

On shared-fact tasks the two products **tie on correctness and on effort**: identical call counts,
and the same join shape on both (list once, then one group fetch per distinct owning team). Neither
API exposes a single "component with its owning team expanded" endpoint, so both agents did the same
manual join — equal friction, flagged on each side. A member-ref-prefix snag the Seikika agent raised
was traced to the run's own brief wording, not the Seikika contract (the payload returns bare member
names plus structural relation edges), so it is **not** a fault. This confirms the deterministic pass:
the products separate on the **access model** (measured above), not on whether an engineer can get the
answer or how hard it is on routine tasks.

## Change action (R2-B) on a real GitLab

Both products ran the **same** scaffolder template (`register-service`, `publish:gitlab:merge-request`)
against a **real GitLab CE 19.6.1** container, each opening a merge request in `acme/infrastructure`
that adds `services/ledger.yaml`. (Setup from the "Run real Backstage templates in Seikika" thread;
Gitea could not answer this — Backstage's Gitea module 0.2.28 has only `publish:gitea`, which creates a
repo, no pull-request action.) The Seikika side needs a build of PR 950 (`38024b0e`), which is **not**
in 0.20.0, so this result is **after 0.20.0**. The Backstage side ran its two real actions
(scaffolder-backend 4.3.2, GitLab module 0.12.4) from a script, not a whole Backstage.

Verified independently through the GitLab API — both merge requests (`!1` Seikika, `!2` Backstage):

| Attribute | Result |
|---|---|
| Title, description, target branch, labels, source-branch setting | **same** |
| Changed file `services/ledger.yaml` (`name: ledger` / `replicas: 2`) | **byte-identical** on both branches |
| Commit message | **differs** — Seikika adds `Seikika-Run:` and `Requested-By:` provenance trailers |

So on a real forge both products deliver the **same change**. The differences are all Seikika doing
*more*, none of which alters the diff: it shows a **preview** (blockers / warnings / effects) before
confirming, stamps **run-provenance trailers** on the commit, and reports the run as **`unverified`**
because the imported action declares no post-check — it did open the merge request, but that is not
called verified. The trailer difference is additive audit metadata (run id + requester), not a
difference in the change. Evidence: `/mnt/project-files/backstage-effort/lifecycle/round3/r2b-gitlab-change.json`.

## Still open (next)

Further role coverage (service-owner and security-reviewer, the access-scoped roles) can be added, but
those exercise the access-model difference already quantified above. The confirming **scored** round
still waits for the first release containing PR 833 (expected 0.20.0); the change-action result above
needs PR 950 on top, so it is labelled after 0.20.0.

## Reproduce

Catalog + both servers: `round3_gen.py /tmp/bc/r3`; Backstage per the frozen guide
(`experiments/setup-signin-ab/guides/backstage-catalog-files.md`) with the catalog pointed at
`/tmp/bc/r3/repos` and the owner-only policy module; Seikika `serve portal-dailyuse` on the
round-3 ndjson. Stand-in: `PORT=4010 node examples/create-service/practice-github.mjs`. Full recipe
and restart steps in project memory (`/channel_private/topics/backstage-comparison.md`).
