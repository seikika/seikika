---
date: 2026-12-27
---

# Daily-use benchmark, Round 2 (harder): people signed in as themselves

**Date:** 2026-12-27
**Who:** maintainer session (thread "Rerun the Backstage benchmarks on 0.18")
**Build of record:** Seikika effort head `939ef1b4` (the 0.20.0 candidate) vs the round-4 Backstage
install (app `0.9.5/prod`, v1.58.0). Reused the `/tmp/bc` work dir and the same four weekly org
snapshots as Round 1 (`experiments/backstage-compare/dailyuse_gen.py`).
**Status:** reported, not scored. Does not move `.seikika/comparisons/` or the ratchet.
**Pre-registration:** `experiments/backstage-compare/DAILYUSE-ROUND2.md` (bars set before the run).

## Why Round 2

Round 1 tied on correctness (88/88 and 22/22) and showed Seikika ~2.6× faster. The coordinator asked
for a harder round: people signed in as themselves with different access; tasks that change something
(requests, approvals, ownership); incidents that need several sources; and real use of the portal
pages in a browser, not only the API. Four channels, each graded against the org model so the grader
never trusts a product to describe itself.

## R2-A — per-user access (`dailyuse_access.py`)

Each sampled person (p0, p1, p3, p5, p8, p20, p47) gets a per-user Seikika PAT
(`seikika token create --user user:pN --scope read`). For each person the probe reads the scorecards
of a component **their team owns** (expect the rule outcomes to be visible) and one **it does not**
(expect redaction), at `GET /v1/entities/component%3AcN/scorecards`, every week.

**Result: 56/56 probes correct across the four weeks (14/week).**
- Owner/admin sees `{"health":{"level":"bronze","rules":{"not-deprecated":{"outcome":"pass"}}}}`.
- Outsider sees `{"health":{"level":"bronze","rules":{"redacted":true,"requires":"can_view_details",
  "visible_to":"portal admins"}}}`.
- The public **summary** (the scorecard level, Bronze) stays visible to everyone; only the **details**
  (per-rule outcomes) are owner-gated. This is the facet split `summary: public, details: owner`
  (D15), enforced by the OpenFGA model's `can_view_details = member from owner or admin from portal`.
- The week-3 access change flips correctly: p0 (moved from g0 to g5 in week 3) sees g0's component
  detail in week 0 and g5's in week 3, and loses g0's.

Backstage side: the bench install wires **no per-user catalog policy**, so there is no per-field gate
to grade against. Backstage's permission framework exists but is not provisioned here; reported
qualitatively, not as an A/B. (Standing one up needs a permission policy backend + per-user tokens.)

## R2-B — change actions

Neither product's change-action **execution** is reproducible in this offline bench:
- **Seikika:** the reference-portal action `install-approved-app` targets `Repository` entities that
  come from a **live GitHub resync** — offline that resync is `HTTP 403` (`GET /orgs/acme/repos`), so
  there are no target entities to preview against. (The connector binaries do build and launch;
  `cargo build --bin seikika-connector-github --bin seikika-connector-git-files`, then
  `SEIKIKA_CONNECTORS_DIR=target/debug`.)
- **Backstage:** the bench's static catalog token is **403 for the scaffolder** ("This token's access
  is restricted to plugin(s) 'catalog'"), the one example template is not ingested
  (`by-query filter=kind=template` → 0 items), and a real template run needs an executor backend
  (git, etc.).

What is inspectable from primary sources without a live run:
- **Seikika's action is a declarative contract in the manifest** (`examples/reference-portal/
  seikika.yaml`): typed `inputs` (`app` `enumFrom` a policy filter that excludes already-installed
  apps; `justification` `minLength: 10`), a `permission` gate (`can_install_apps`), conditional
  `approval` routing (`policy.approvedApps[inputs.app].approval == 'security' ? ['group:security'] :
  []`), CEL `preconditions`, an `executor` (`type: connector`, `identity: user` — acts for the
  requester, connector holds its own credentials), and an `expect.postcondition`
  (`inputs.app in entity.installedApps`) with a `refresh` and a `within: 2m`. It is also promoted to
  an MCP tool (`mcp.promote`) and a UI bundle.
- **`seikika run`** drives the whole lifecycle with no server: list → `--input` preview (effects +
  confirm token) → `--confirm` run + postcondition verify → `--verify` the record; and across
  federation a parent portal holds approvals (`--as` requests, `--approve`/`--reject` decides, the
  last approval signs the grant).
- **Backstage's action** is a scaffolder `Template` entity whose steps run in its backend.

Conclusion: both are real self-service surfaces. Seikika's contract (permission + approval +
postcondition) is inspectable and previewable offline from the manifest; Backstage's requires a
provisioned scaffolder backend with scoped auth and executors. Execution parity was not demonstrated
on either side here — stated plainly rather than faked.

## R2-C — incident needing several sources (`dailyuse_agent.py` incident task)

An on-call agent is told only "component:c15 is paging" and must name the owner, the system, the
sibling services in that system, and the people to page — a task that needs the owner edge, the
system edge, the system's membership, and the owning team's membership.

**Both products returned the exact ground truth:** owner `g3`, system `s7`, co-services
`c23/c31/c39/c47/c55`, people `p3/p11/p15/p23/p27/p35/p39/p47`.

Effort (calls):
- **Backstage: 3.** Its `by-name` response carries dense `relations` (ownedBy, partOf, and the
  group's `hasMember`), so owner, system and the paging roster come back with little fan-out.
- **Seikika: 5.** One depth-2 `graph` call collapsed owner + system + co-services into a single
  response (a strength over per-edge fetching), but team membership is a **field on the group**, not a
  graph edge, so it took one extra `get`; and one call was wasted on the `graph` tool's
  `entity`-vs-`id` argument confusion (the same friction seen with `owner_of` in Round 1).

Both agents independently flagged that c15's owner (g3) is **not** the owner of its system s7 (g7) —
a real nuance for who actually gets paged.

## R2-D — real browser pages (`dailyuse_browser.cjs`, headless Chromium)

Drove each product's actual web UI with the pre-installed Playwright/Chromium.

- **Seikika: browsable out of the box.** Served with dev identity (`SEIKIKA_AUTH_MODE=dev`; the UI
  reads `?as=user:…` and sends it as the `x-seikika-user` header), the entity page at
  `#entity/component%3Ac15` renders the correct current facts — **Owner Team 3, System System 7,
  Lifecycle experimental, Title Service 15** — and the scorecard. **The per-user gate is visible in
  the rendered page:** signed in as the owner p3 the page shows "1 check on this record · 1 passed"
  and "1 of 1 pass"; signed in as the outsider p20 the page shows the same "health Bronze, Top level"
  summary but "0 of 0 pass" — the per-rule checks are withheld. The catalog list's per-row Bronze
  badges (the public summary facet) are identical for both, as they should be.
- **Backstage: not browsable in this bench.** The frontend refuses guest sign-in — "You cannot sign
  in as a guest, you must either enable the legacy guest token or configure the auth backend to
  support guest sign in." No catalog page renders without standing up an external auth backend
  (GitHub/OIDC/etc.), which this offline install does not have. Even the catalog **REST** now requires
  the static bearer token (`401 Missing credentials` without it).

This is **setup friction in the bench, not a claim that Backstage lacks a UI** — a real Backstage
deployment configures auth. But it is a real difference in time-to-first-page: Seikika served a
working, identity-aware page immediately; Backstage required auth configuration first. Backstage's
catalog facts are still proven in this benchmark through its REST API (Round 1 and R2-C).

Screenshots: `/mnt/project-files/backstage-effort/lifecycle/round2-browser/`
(`shot-seikika-p3_owner.png`, `shot-seikika-p20_outsider.png`, `shot-backstage.png`).

## Faults / friction

- No new product faults. The two Round-1 agent-surface frictions (`owner_of` fallback; `graph`/`get`
  on a person not showing teams) were **fixed for after-0.20.0** by the production-grade thread
  (reproduced on `examples/backstage-files`; on branch `after-0.20`, based on 939ef1b4). Not in
  939ef1b4 or PR #833, so they still show in this build — recorded as-is. Note from that thread: a
  plain `get` on a person still shows no teams by design (membership lives on the group, one source);
  if a future agent starts with `get` and gives up, reopen it.
- Harness friction: the reference-portal's action lifecycle can't be previewed offline (live GitHub
  source). A fully offline action demo would need a file-source portal with an executor that writes
  locally; noted for a future round.

## Reproduce

```
# per-user access (Seikika)
cd experiments/backstage-compare
BENCH_PG=postgres://postgres@127.0.0.1:54350 python3 dailyuse_access.py   # no -I: imports measure

# incident (both), week 2, on-call role
python3 dailyuse_agent.py serve seikika 2 18090   # and: serve backstage 2 7007
# then the incident task from dailyuse_truth.py

# browser (both); start the two servers above first, Seikika in dev mode for the UI
/opt/node22/bin/node dailyuse_browser.cjs
```

Pre-registered bars and personas: `DAILYUSE-ROUND2.md`. Org model + truth:
`dailyuse_gen.py`, `dailyuse_truth.py`.
