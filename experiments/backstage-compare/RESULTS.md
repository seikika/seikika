# Results: Seikika against Backstage, beyond DX

## 0.20.0 scored run (2026-12-29)

The first scored round against a **published release containing PR 833**: Seikika `v0.20.0`
(commit `106076cf9`, image `seikika-local:0.20.0`, OpenFGA v1.22.1) vs Backstage v1.58.0
(create-app 0.9.5). Medians of 5 per arm per size, parity rule D01M857ZB468ZM2YS6GNSEG6YB9.
Records in [.seikika/comparisons/](../../.seikika/comparisons); benchmark outcome and
`experiments/claims/backstage-compare/decision.json` updated (scope: outcome, `check:claims`
passes). Kept local pending the 0.21.0 release; raw JSON in
`/mnt/project-files/backstage-effort/scored-0.20.0/`. Full write-up:
[research log](../../docs/research-log/2026-12-29-0-20-0-scored-comparison-round-against-backstage.md).

**Seikika is ahead or at parity on 8 of 9 factors and behind only on capabilities — there solely
on `community` (4 contributors vs 2,826).** Every functional capability now ships and is at parity
(docs, API docs, docs search, templates, Kubernetes, notifications, scorecards, permission rule,
MCP read); that is the change from round 3, which was behind on capabilities because 0.19-era
Seikika lacked them. Security is now 3 rules ahead (owner-only fields and both extension-isolation
rules, the last true on the image).

10k medians, Seikika vs Backstage: ready 1.06 / 5.2 s; catalog-readable 3.0 / 53.8 s; get 35,685 /
2,211 rps (p95 0.71 / 11.03 ms); list 2,489 / 192 rps; cold get 21,043 / 2,394 rps; recovery 0.46 /
3.19 s; loaded memory 217 / 795 MB; install 319 / 668 MB; 1,349 / 2,848 packages; 17 / 87 known
vulns; 100% / 0% provenance; upgrade 0 / 48.2 lines.

Losses stated plainly: capabilities behind on `community`; `highVulns` = 1 (OpenFGA 1.22.1,
GHSA-637h-v79h-mvqf) fails the high=0 bar though far under Backstage's 60; `rollbackManualSteps` = 1
(the 0.20.0 policy-approval restart to go back by binary) fails the 0-step bar, Backstage 1.2;
loopback-by-default fails for both. Two harness fixes were needed to run against 0.20.0 (prepare.sh
image program list; footprint.py import), no measurement logic changed.

---

*Round 4 ran 2026-12-25 on the harness at `c5e2ca9b`. It is a rehearsal against the shipped
`seikika-local:0.17.0` image (built from the release's own Dockerfile and archives, OpenFGA
v1.22.1) and Backstage v1.58.0 (create-app 0.9.5, Node 24.24.0), set up by
[prepare.sh](./prepare.sh) and driven by [run.sh](./run.sh). It is release-agnostic: when Seikika
0.18 publishes (PR 815 is still open as of this run; PR 818, which split the security and
capabilities scorecards into cumulative levels, has merged and this branch includes it), the same
two commands rerun it against 0.18, and that will be the scored round. Round 4 adds three things the
earlier rounds did not measure — uncached (cold) reads, two instances on one database, and the
connector sandbox rerun on the image — and it is three reps per arm, not five, so its medians are
indicative, not the scored figures. Round 3 (2026-11-23, harness `e66526c`, scorecards and Seikika
at `581be50`) remains the last adjudicated round; its verdict stands. Rounds 1 and 2 ran on the
harness frozen at `dfeeea4`. The adjudication of rounds 1 and 2 is
[ADJUDICATION.md](./ADJUDICATION.md); round 3 answers it ([§ Round 3](./ADJUDICATION.md#round-3)).
Raw results for every round are in [results/](./results); the product records the scorecards read
are [.seikika/comparisons/](../../.seikika/comparisons). Those scored records stay at round 3, the
last adjudicated round: round 4 is a rehearsal, so it does not move the ratchet. Its numbers are in
[results/](./results) and the tables below, and the records update when 0.18 is the scored run.*

## Added after the rounds

Later on 2026-12-25, docs, API docs, docs search, software templates and Kubernetes workloads became
true for Seikika in [facts.yaml](./facts.yaml), each with its evidence. The 0.17.0 image that round 4
ran has none of them. The [product records](../../.seikika/comparisons) describe the version they
name, so they keep round 3's values until the scored run measures a release that ships these
features. On these facts alone, capabilities would remain **behind**: notifications and community are
still missing. Backstage's Kubernetes plugin also does more: it shows logs, pod metrics and custom
resources. No measured number includes the cost of holding documents. The tables below are the rounds
as they ran, so they still count the five as losses.

On 2026-12-26 a component's page also began to show ten other tools' data and the portal a tech radar
([evidence](../../docs/research-log/2026-12-26-which-backstage-plugins-teams-install-and-the-tools-behind-them.md)).
No pre-registered rule asks for either, so no factor counts them. Of the 32 most downloaded plugins that are not
part of Backstage, 11 still have no equivalent.

## Effort-branch build (unreleased, 2026-12-25)

A pre-release check of whether the known losses close before 0.18 ships, run on a release build of the
effort branch `claude/project-thread-yg2tk3` @ **15f5f8d0** (`seikika 0.18.0`, OpenFGA v1.22.1) against
the same round-4 Backstage install (v1.58.0, create-app 0.9.5). Binary-based factors only — perf, cold
reads, two instances, the security and MCP probes — medians of 3 per arm at 1k and 10k. It does **not**
move the scored records (methodology reserves that for the first run against a published 0.18). Raw
JSON and the full write-up: [research log](../../docs/research-log/2026-12-25-backstage-comparison-effort-branch-build.md).

**Both round-4 losses close on this build. One unscored measure favours Backstage: how reads scale
with a second instance.**

- **Cold (uncached) reads — was behind, now ahead.** At 10k, getUncached 22,632 rps / 0.78 ms and
  listUncached 933 rps / 21.8 ms (round 4 on 0.17.0: ~2,009 / 13.2 and ~17 / 1123, both behind
  Backstage). Backstage cold is 3,253 / 7.75 and 609 / 60.0. **Cause of the old loss:** the
  per-snapshot decision cache (`decisions.rs`) paid full OpenFGA cost on the first touch of each tuple
  after a catalog change. **Fix:** PR #841's in-process snapshot-tuple evaluator
  (`crates/seikika-authz/src/graph.rs`), on the effort branch and **not on main** — so the first
  published 0.18.x will still show the loss unless #841 lands first. `SEIKIKA_AUTHZ_CHECKS=snapshot`
  (default on) / `verify` / `openfga`.
- **Notifications — was the one capability gap, now shipped.** `/v1/notifications` (+ `/read`,
  `/unread`, `/settings`), the `PortalNotifications` UI, the `list_notifications` MCP tool (24 tools
  now, 21 read-only), and a delivery acceptance script. `capNotifications` flips to true in
  [facts.yaml](./facts.yaml), leaving `community` (4 vs 2,826 contributors) as the only capability
  Backstage still leads. The 0.17.0 image has none of this, so the scored records keep round 3's
  values until a release ships it.

Warm perf, footprint (rss 210 MB vs 793 MB at 10k), security (all four refusals pass; smaller MCP
payloads) and multi-instance (both serve; survivor change 0.68 s vs 11.88 s at 10k) are all ahead, as
in round 3.

**A second instance adds read speed when it gets a processor core of its own.** In the harness, all
processes share one 4-vCPU VM and 16 connections in total, and warm 10k gets fall from about 43,000 rps
on one instance to about 39,000 on two (39,361 to 33,651 in the earlier run). Backstage rose from 2,285
to 4,658 in that run. With each instance pinned to one core and the load generator to the other two, one
instance serves 30,350 rps and two serve 42,246 at the same 16 connections, and 61,434 at 48. So
competition for the shared cores explains the dip, and no limit inside Seikika showed up to that rate.
Doubling the cores added 39% at 16 connections and 47% at 32, less than double. More than two instances
and separate hosts were not measured. The scored round should pin the processes or add this measure.

**Still needs a published release/image, not measurable on the branch here:** supply chain
(`knownVulns`/`highVulns`/`provenancePercent` — osv.dev is blocked this session, and the new
`lettre`/`oci-client` deps are unverified; the round-4 high vuln was in the bundled OpenFGA binary),
`installMb`, the connector sandbox on the image, and upgrade/rollback line counts (release-to-release).
The scored run against the first published 0.18.x then only confirms these.

### Rerun on the current effort head (72b2424d, 2026-12-26)

Reran the binary-based factors on the current head (PRs #865, #870, #878, #879 and newer main).
**No regressions; several improvements.** At 10k, warm list rose +25% (2,777 → 3,465 rps, p95 9.29 →
7.39 ms) and cold get +23% (22,632 → 27,871 rps). #874, which batches graph traversal, is the likely
cause, but it was not measured on its own. Warm get, cold list, memory, security and the two
instances held their round-4 standing. The MCP surface grew to 27 tools (24 read-only), adding
`panels` (#879's tool panels — what a team's other tools know about a component, Backstage's
plugin-card analogue) and `workload_activity`/`workload_logs` (#870 — a workload's events, CPU, memory
and logs); `mcpToolsListBytes` is 14,743, still under the 32 KB bar. Integration coverage is recorded
in [integration-evidence.md](../../docs/design/integration-evidence.md): integrations are proven
against independent software (Emulate, Postfix/Dovecot, Mattermost, k3s, Keycloak), not real services.
Full write-up: [research log](../../docs/research-log/2026-12-26-backstage-comparison-effort-head-72b2424d.md).

### Rerun on 0.20.0 main vs the effort head (8190bc6c / 13ea6eed, 2026-12-27)

Full reads + memory + two-instance comparison on **main @`8190bc6c`** (0.20.0's code, the #833
merge) and the **effort head @`13ea6eed`**, beside the same Backstage install. **No regression on
the effort branch:** every 10k three-run-median delta against 0.20.0 main is under the 10% parity
line (warm get −1.8%, warm list −4.3%, cold get −3.5%, cold list +1.5%, loaded RSS +1.2%). The
**two-instance ratio is unchanged**: identical 91% two-instance/one-instance get ratio on both builds
(single-run dips did not survive medians). Both Seikika builds still dominate Backstage: 10k warm
get ~46k vs 2.9k rps, cold get ~30k vs 3.3k, loaded RSS ~216 MB vs 686 MB, ready <1 s vs 3.7 s.
Full write-up:
[research log](../../docs/research-log/2026-12-27-performance-comparison-0-20-0-main-vs-effort-branch-vs-backstage.md);
raw JSON in `/mnt/project-files/backstage-effort/perf-0.20-vs-effort/`.

### Lifecycle benchmarks (lived experience, reported-not-gated)

Beyond the scored factors, a growing set of operator-lifecycle runs on effort-branch builds — how it
feels to run Seikika over time beside Backstage. These are not scored rules.

- **Backup and restore** ([backup.py](./backup.py), 10k on the ada101e0 build,
  [research log](../../docs/research-log/2026-12-26-backup-and-restore-lifecycle-benchmark.md)): both
  products restore to a working portal (`restoredOk` true each), and a **control** — restart on empty
  databases with the catalog source removed — fails for both, so the check is not passing on
  leftovers. For Seikika a **runtime-ingested canary** (in no file) comes back after restore and is
  absent in the control, proving the catalog rides in the database dump: one `pg_dump -Fc` of a single
  database (15.7 MB on disk → **189 KB** compressed; dump 0.06 s, restore 0.27 s, ready 0.87 s). On
  start Seikika recomputes derived state and republishes OpenFGA's tuples from the stored records
  (`state.rs`), so the dump carries records, not tuples. Backstage spreads state across **13**
  `backstage_plugin_*` databases (251.6 MB → 8.84 MB; dump 1.79 s, restore 2.29 s, ready 2.42 s) and
  re-reads its catalog from the `file` location on start, so for Backstage the catalog comes from the
  file, not the restored database. A full backup is the databases **plus** the portal/config directory
  and secrets for both. The authorization probe is narrow (anonymous and forged refused, client token
  reads); per-user visibility is not exercised.

- **In-place upgrade execution** ([upgrade-exec.py](./upgrade-exec.py), 10k, on the fixed head b6de8913
  with PR #900, [research log](../../docs/research-log/2026-12-26-seikika-in-place-upgrade-execution.md)):
  load the catalog with a runtime canary on the old binary, stop it cleanly, then start the new binary
  on the **same** database with **nothing extra**. Both **released 0.17.0 → fixed and released 0.19.0 →
  fixed come ready on their own** (no `SEIKIKA_REPLACES_POLICY`) in **0.62 s**, **~2.6–2.9 s**
  single-instance downtime, catalog + canary + authz survive, schema migrated in place (50 → 106
  columns). This benchmark earlier found that a naive upgrade **never became ready** — the policy digest
  covered the core's own reserved kinds, whose text drifts between releases, so the new binary refused
  to publish its policy; **PR #900 fixes it** by accepting the digest the released versions wrote, and
  both runs confirm the stall is gone (matching the production thread's 10/10 released upgrades). An
  *unreleased* build whose `kinds.yaml` differs from the released one would still ask for the variable,
  but that is an unreleased-build artifact, not a released-to-released concern. Backstage cross-version
  *execution* is not measured (only v1.58.0 installed); `upgrade.py` scores change *size* for both.

- **Rollback: in-place downgrade vs restore-from-backup** ([rollback-exec.py](./rollback-exec.py), 10k,
  fixed head → released 0.19.0,
  [research log](../../docs/research-log/2026-12-26-seikika-rollback-restore-from-backup.md)): load on
  the old binary with a runtime canary, take a pre-upgrade dump, upgrade, then try the ways back. An
  **in-place downgrade with nothing extra stalls** on the policy guard; restarted with
  `SEIKIKA_REPLACES_POLICY` set to the hash the warning names, **the old binary comes ready in 1.09 s**
  with catalog + canary + authz intact — even though the database carries migration 0011 and the new
  tables. So **migration 0011 does not block the old binary; the policy guard is the only gate**, and it
  is satisfiable with the one variable. **Restore-from-backup** needs nothing extra: the old binary
  comes ready **on its own** in **1.20 s** and the schema reverts. Rule: an in-place downgrade needs the
  variable; restore-from-backup needs only the dump, and loses what was written after it. Backstage has no symmetric story to execute here
  (one version installed); its rollback is forward Knex migrations with ~1.5 manual steps per release
  (`upgrade.py`). Failure drills and sustained-load soak are with the self-use thread.

- **Daily use over simulated weeks** ([dailyuse.py](./dailyuse.py) +
  [dailyuse_agent.py](./dailyuse_agent.py), effort head 939ef1b4 (the 0.20.0 candidate; agent channel
  on the prior head 762276a7, frictions re-confirmed on 939ef1b4),
  [research log](../../docs/research-log/2026-12-27-daily-use-benchmark.md)): one engineering org
  evolved over four weekly snapshots (a reorg that dissolves a team and leaves one orphan, a churn week
  that retires and adds services, an access-change week), with five roles (new joiner, service owner,
  on-call, platform engineer, security reviewer) asking realistic questions each week. Answers are
  computed from the org model, so the grader never trusts a product to describe itself. **On
  correctness the two are even through every change — 88/88 each on the browser/API channel across all
  four weeks, 22/22 each on the agent channel (week 2), including retired components (both 404) and the
  deliberate orphan (both report the dangling owner).** The differences: **Seikika answers reads ~2.6×
  faster** (median 1.0 ms vs 2.7 ms; p95 3.2 vs 8.9), consistent in every role, with effort tied at
  120 calls. A fresh **agent** completes every role on both surfaces (Seikika MCP's 27 tools; Backstage
  catalog REST); Seikika's one `query` answers estate-wide aggregation in fewer calls. **Published
  losses (Seikika agent surface):** the obvious `owner_of` MCP tool returns a misleading
  `not-found (404): Component has no field ownership` for a component owned via the standard `owner`
  ref (it answers CODEOWNERS evidence, a different thing), so an agent must fall back to `get`/`query`;
  and the `User` entity does not surface `memberOf`, so "which teams is this person on" needs a
  group-side reverse query where Backstage reads it from the user directly. Both small, both filed as
  faults (both since **fixed for after-0.20.0** by the production-grade thread: `owner_of` now falls
  back to the `owner` field and says it is unverified, and `graph` on a person lists the teams that
  have them as a member). Per-user authorization is not compared here (both channels use a full-access
  token; the bench Backstage has no per-user policy); that A/B is Round 2. Reported, not scored.
- **Daily use, Round 2 — harder, people signed in as themselves**
  ([research log](../../docs/research-log/2026-12-27-daily-use-benchmark-round-2.md),
  pre-registered in [DAILYUSE-ROUND2.md](./DAILYUSE-ROUND2.md), same four weekly snapshots, effort
  head 939ef1b4): four channels, each graded against the org model.
  - **R2-A, per-user access ([dailyuse_access.py](./dailyuse_access.py)):** each sampled person is
    given a per-user token and probed on a component their team owns and one it does not. **Seikika
    enforces owner-only scorecard detail: 56/56 probes correct across the four weeks** (owner/admin
    sees the rule outcomes; an outsider gets `redacted` with `requires: can_view_details`), and the
    week-3 access change flips correctly (p0 sees group g0's detail in week 0, group g5's in week 3).
    The public summary (the scorecard *level*) stays visible to everyone — the facet split
    (`summary: public, details: owner`). The bench Backstage install wires no per-user catalog policy,
    so there is no equivalent per-field gate to grade on that side; Backstage's permission framework
    exists but was not provisioned in this install.
  - **R2-B, change actions:** neither product's change-action *execution* is reproducible in this
    offline bench — Seikika's reference action targets entities from a live GitHub resync (403
    offline) and Backstage's scaffolder needs a scaffolder-scoped token (the bench's catalog token is
    403 for it) plus a running executor. What is inspectable without a live run: **Seikika's action is
    a declarative contract in the manifest** — typed inputs, a `permission` gate (`can_install_apps`),
    conditional `approval` routing (`… ? ['group:security'] : []`), CEL `preconditions`, an `executor`
    that acts for the requester, and an `expect.postcondition` with a `refresh` and a `within` — and
    `seikika run` drives the whole preview → confirm → verify lifecycle (and request/approve/reject
    with a signed grant across federation) with no server. Backstage's action is a scaffolder Template
    entity whose steps run in its backend. Both are real self-service surfaces; Seikika's contract is
    inspectable and previewable offline, Backstage's requires a provisioned backend.
  - **R2-C, incident needing several sources ([dailyuse_agent.py](./dailyuse_agent.py) incident
    task):** an on-call agent, given only "component:c15 is paging", must name the owner, the system,
    the sibling services in that system, and the people to page. **Both products returned the exact
    ground truth** (owner g3, system s7, co-services c23/c31/c39/c47/c55, members p3/p11/p15/p23/p27/
    p35/p39/p47). Effort: Backstage 3 calls (its dense `relations` carry owner, system and members
    without fan-out); Seikika 5 (one depth-2 `graph` collapsed owner + system + co-services into a
    single call — a strength — but membership is a field not a graph edge, so +1 `get`, and +1 was
    wasted on the `graph` tool's `entity`-vs-`id` argument confusion). Both agents flagged that c15's
    owner (g3) differs from its system's owner (g7) — a real paging nuance.
  - **R2-D, real browser pages ([dailyuse_browser.cjs](./dailyuse_browser.cjs), headless Chromium):**
    **Seikika's UI is browsable out of the box** — loaded as a signed-in person (`?as=user:…`, dev
    identity) it renders the entity page with the correct current facts (Owner Team 3, System
    System 7, Lifecycle experimental) and the scorecard, **and the per-user gate is visible in the
    page**: the owner p3 sees "1 of 1 passed" with the rule breakdown, the outsider p20 sees the same
    Bronze summary but "0 of 0 pass" with the checks withheld. **Backstage's frontend could not be
    browsed in this bench**: guest sign-in is disabled in the install ("you must enable the legacy
    guest token or configure the auth backend to support guest sign in"), so no catalog page renders
    without standing up an external auth backend. This is setup friction in the bench, not a claim
    that Backstage lacks a UI — but it is a real difference in time-to-first-page: Seikika served a
    working, identity-aware page immediately; Backstage required auth configuration first.
    Screenshots: `/mnt/project-files/backstage-effort/lifecycle/round2-browser/`.
- **Daily use, Round 3 — a fair Backstage setup, then the reruns**
  ([research log](../../docs/research-log/2026-12-27-daily-use-benchmark-round-3.md),
  `round3_gen.py`): Round 2's browser and per-user-access comparisons were not a fair fight (the bench
  Backstage had guest sign-in disabled and no per-user policy). Round 3 gives Backstage a competent
  setup — a real OIDC browser sign-in, an owner-only `catalog.entity.read` permission policy, and a
  scaffolder — and reruns the tasks on both products against **identical data** (one org model emitted
  as both a Backstage catalog and a Seikika ingest). **R2-D browser:** both are now equally browsable;
  a signed-in person sees the correct facts on each, and Seikika additionally surfaces its per-user
  scorecard-detail gate in the page. **R2-A per-user access:** both now gate per user, so it is a fair
  A/B — and the finding is that the **models differ**: Backstage (the documented owner-only policy)
  hides whole non-owned entities (`ada` sees 3 of 9, `edsger` the mirror), while Seikika keeps entities
  and summaries visible to everyone signed in and gates the scorecard **detail** to owners. Neither is
  "more correct"; a matched owner-only-read Seikika config exists
  (`examples/backstage-permissions`) for an identical-policy A/B. **R2-B change action (real GitLab):**
  both products ran the **same** scaffolder template (`register-service`,
  `publish:gitlab:merge-request`) against a real GitLab CE 19.6.1, each opening a merge request that
  adds `services/ledger.yaml`. Verified through the GitLab API, the two merge requests match on title,
  description, target, labels and the byte-identical changed file; the only difference is Seikika
  stamping `Seikika-Run`/`Requested-By` provenance trailers on the commit. Both deliver the same
  change; Seikika does *more* without altering the diff — a preview before confirm, commit provenance,
  and an honest `unverified` state (the imported action declares no post-check). Needs a build of
  PR 950 on top of 0.20.0, so labelled **after 0.20.0**. (Gitea could not answer this: Backstage's
  Gitea module has no pull-request action.) **Role runs (lived experience):** fresh agents on both
  products, on-call incident and core-escalation multi-hop, **tie on correctness and effort** (3 HTTP
  calls each, equal join-shape friction) — the products separate on the access model, not routine-task
  difficulty. Reported, not scored.
- **Daily use Round 4 — the platform team's month (operator SDLC)**
  ([research log](../../docs/research-log/2026-12-27-daily-use-benchmark-round-4.md),
  `DAILYUSE-ROUND4.md` pre-registered before the run): everyday reading ties, so this round takes the
  two operator tasks no thread had measured as a lived A/B, and hunts for **Backstage wins**. **Task 2
  (why is an entry missing or stale?) — no Backstage win on 0.20.0** (an earlier "Backstage wins"
  reading is **withdrawn** as a test artifact; see below). Confirmed firsthand on PR 833 head
  (commit **`d8ca5f3a`**, the 0.20.0 code), Seikika reading catalog **files** via `git-files` with the
  operator signed in as **admin**: when a previously-good catalog file breaks — whether invalid YAML
  (parse-broken) **or** readable-but-invalid (required `spec.owner` removed) — Seikika **keeps the
  last-good entity serving (200)** and reports the file + component + reason to operators via a server
  `WARN` ("…what it declared before stays until it is repaired") and `connectors[].failed_reads`
  (`status: partial`). Fair framing vs Backstage: Backstage puts `level: error` on the entity for
  *everyone* to see; Seikika keeps the entity serving and surfaces the fault to *operators* — different
  philosophies, not a Seikika deficiency. The keep-last-good is **new in 0.20.0** (PR 833, `0e88c242`);
  published 0.19.0 lacks it. The earlier "silently drops, no diagnostic" finding was two stacked test
  errors — a 0.19.0 binary and a file-truncating edit script that wrote an *empty* file (an empty file
  declares nothing and is correctly dropped on any version) — now withdrawn. Scenario 2 (stale source)
  **resolves in Seikika's favour** on the files setup: git-files reconciles and removes a dropped entity
  within ~5s (faster than Backstage's orphan-then-remove), restoring it when the file returns; the
  earlier SCIM staleness was the `builtin:scim` connector's incremental model, not Seikika's catalog
  model. Inverse also noted: Seikika's `lifecycle` enum catches an invalid value Backstage's free-form
  field does not. **Task 1 (grant a new on-call group read access to detail) — a Backstage win on grant
  granularity (commit `d8ca5f3a`).** Seikika gates detail *fields* by a fixed facet ladder
  (`public`/`view`/`owner`/`operator`/`none`); the restricted field is `operator` = portal-admins-only,
  with **no level for a custom group**, so the only native way to grant the on-call group is to make
  them **portal admin** — verified to over-grant (the on-call member then also reaches `/v1/views/ops`
  and `/v1/connectors`). Backstage's code policy grants **exactly** `catalog-entity` read to the group
  (no write/refresh). Loop: Seikika edits YAML + validate + restart (no build) but hits the 0.20.0
  policy-approval restart (a second restart with `SEIKIKA_REPLACES_POLICY=<active hash>`; patch 0010
  after 0.20.0 removes it); Backstage needs a TS edit + `yarn build:backend` (14s warm) + bundle
  extract + restart. H2 (shorter Seikika loop) holds with that caveat; **H3 (Backstage edge on
  granularity) confirmed**. Counterpoint: Seikika gates individual fields, finer than Backstage's
  whole-entity gate — granular on different axes. Seikika arm run + verified firsthand; Backstage arm
  edit + build verified, full OIDC sign-in verification not executed. **Rerun on PR 973 (commit
  `2675b1a6`) — gap CLOSED.** PR 973 adds `authz.readers` (named groups read a restricted field/scorecard
  part without admin). Verified firsthand: the on-call group now reads exactly `apiSuppliers` with 403 on
  ops/connectors/refresh and no other field leaked — the admin over-grant is gone. Backstage re-verified
  with **full OIDC sign-in** (edsger reads all 9, ada only her 3, mallory denied); "exactly read" on
  Backstage requires scoping the grant to `catalog.entity.read` by name (the naive
  `isResourcePermission('catalog-entity')` over-grants refresh/delete — caught and fixed). Both now grant
  exactly read; Seikika's `authz.readers` is declaratively read-scoped (it cannot name a write or a refresh), so Seikika no longer falls short and is arguably safer on this axis. Reported, not
  scored.
- **Daily use Round 5 — operator integrations & recovery (operator SDLC)**
  ([research log](../../docs/research-log/2026-12-27-daily-use-benchmark-round-5.md),
  `DAILYUSE-ROUND5.md` pre-registered; commit `d8ca5f3a`). **T1 (add an integration the portal lacks) —
  a tie on adding a catalog source.** Both add a second catalog source via config + restart with no code
  build (Seikika: a second `builtin:git-files` connector; Backstage: a `catalog.locations` entry); the
  new component appears on both (count 9→10, correct owner/system). Seikika's only extra cost is the
  0.20.0 **manifest-change policy-approval restart** — the guard fires even for adding a connector, so a
  second restart with `SEIKIKA_REPLACES_POLICY` (patch 0010 removes it after 0.20.0). H1 (ecosystem
  breadth) is a real Backstage edge on **tool plugins**, not catalog sources — stated qualitatively (no
  tool-plugin A/B run; needs real services). **T2 (upgrade) and T3 (recover from a bad change)** are the
  operator-loop synthesis of already-measured mechanics (upgrade-exec.py / rollback-exec.py + the
  deployment/production threads), not re-measured: Seikika's loops need no code build but carry the
  policy flag on rollback/replay; Backstage's `versions:bump` is one guided command with a rebuild; no
  data loss on either. Reported, not scored.

## Verdict

**The factor verdict is unchanged from round 3: Seikika is ahead of Backstage on seven of the eight
pre-registered factors and behind on one, capabilities.** Extensibility, which the README counts
inside capabilities, is scored as a ninth scorecard (a deviation, below); Seikika is ahead on it.
Round 4, on the shipped 0.17.0 image, moves one rule: credential isolation, which round 3 failed,
now passes on the image, so security is **3 / 5 / 0**. This is the Compare view of the Seikika for
Seikika report:

| Factor (scorecard) | Standing | Rules ahead / parity / behind |
|---|---|---|
| Performance (`vs-backstage-performance`) | **ahead** | 7 / 0 / 0 |
| Footprint (`vs-backstage-footprint`) | **ahead** | 5 / 0 / 0 |
| Security (`vs-backstage-security`) | **ahead** | 3 / 5 / 0 (round 3: 2 / 6 / 0) |
| Supply chain (`vs-backstage-supply-chain`) | **ahead** | 4 / 0 / 0 |
| Change safety (`vs-backstage-change-safety`) | **ahead** | 4 / 0 / 0 |
| Org fit (`vs-backstage-org-fit`) | **ahead** | 1 / 1 / 0 (federation: neither) |
| Agent surface (`vs-backstage-agent-surface`) | **ahead** | 2 / 1 / 0 |
| Extensibility (`vs-backstage-extensibility`) | **ahead** | 2 / 0 / 0 |
| Capabilities (`vs-backstage-capabilities`) | **behind** | 0 / 6 / 7 |

The capabilities Seikika lacks are docs search, docs, software templates, API docs, Kubernetes,
notifications and community (4 contributors against 2,826). Self-service actions are built and
federated (M5, D01M86BY3YQX3SA1W99QXF1QA1H), but they run commands on connectors rather than
scaffold a new component from a template, so the software-templates capability is still a loss.
Seikika's own bars still fail in these places: known vulnerabilities (round 4: 17, one high — the
OpenFGA binary), no federation, listening on every interface in its image, and the capabilities
above. Each is published as a loss, not waived.

**Where Seikika loses that round 3 did not show.** Round 4's new cold-read measure is a clear loss:
on reads that miss the per-snapshot decision cache, Seikika is about half Backstage's throughput on
single-entity gets and far behind on filtered lists (details below). Seikika pays full OpenFGA
authorization on the first touch of each entity after every catalog change; Backstage's template
policy is `allow-all`, so it has no such cost. This is not a scored rule, but it is a real
regression against Backstage on the cold path and is published here so a future round can gate it.

**What changed since round 2.** Three corrections from the adjudication, each against Seikika,
and one harness defect that flattered Backstage:

- **Backstage's lists were empty in rounds 1 and 2.** Its filter named the owner as
  `group:default/g3`; `spec.owner` holds `group:g3`, so every list returned no items, fast. Round 3
  filters on the stored value, and an equivalence gate now stops a run unless both products page out
  the same owner and component pairs. With real items, Backstage's 10k list fell from 1,279 to 474
  req/s: round 1's loss on lists stands at about 2.4× rather than 6×, and round 2's margin was
  understated. The 2.4× is a cross-round estimate; the adjudicator reran Backstage under round 1's
  conditions with the filter fixed and got 432 to 482 req/s (two runs, ADJUDICATION.md R3.6).
- **Loopback is judged on the image.** The image sets `PORT=8080`, so Seikika listens on every
  interface, like Backstage. The rule is now *parity*, both failing, not *ahead*.
- **Scorecards count add-ons.** Backstage's Tech Insights community plugin counts, as the brief
  says, so the scorecards rule is *parity*, not *ahead*.
- **The client token is read-only.** Backstage's static token now carries `accessRestrictions` for
  catalog reads, so its client can no longer delete an entity: *parity*, not *ahead*. MCP gets a
  second, unrestricted token. Backstage delegates a token to the plugins MCP calls only when its
  restriction names no permissions, so a read-only token gets 403 on MCP. A token scoped to
  plugins works, but it can still delete an entity (204, ADJUDICATION.md R3.5): an agent token
  that can use MCP cannot be made read-only. The rule is scored on the read-only REST token, which
  favours Backstage; Seikika uses one token for both, and it cannot delete. With a plugin-scoped
  token, Backstage's tool list is 14,744 bytes rather than 20,500; Seikika is ahead either way.

Credential isolation was *ahead* in rounds 1 and 2 on evidence the adjudicator found too thin. Two
Seikika changes made before the round 3 freeze close the two leaks it named (below), but the round 3
adjudication found a third: a same-user connector reads OpenFGA's memory. **The rule is a fail, so
security is 2 / 6 / 0, not the 3 / 5 / 0 this round's records first said.**

## Performance and memory

Medians of 5 runs per arm, arms alternating, oha 1.10.0 at 16 connections for 10 s per read, on
one 4-vCPU VM. Seikika authorizes every read through OpenFGA, checking each decision once per
snapshot and then serving it from a cache; Backstage runs its template's `allow-all` policy. Round 3
spreads reads over 1,000 ids and all 50 owners; rounds 1 and 2 read one id and one owner each. So
round 3's Seikika reads are mostly cache hits: the adjudicator's probe over all 10,000 ids gave
about 36,000 to 37,000 gets per second, against 56,500 here and Backstage's 4,150.

### Round 4: Seikika at the 0.17.0 image (rehearsal)

Medians of 3 runs per arm, oha 1.10.0, 10k corpus, on one 4-vCPU VM. Cached reads spread over 1,000
ids and all 50 owners, as in round 3. Seikika is ahead on every cached and startup measure:

| Fact | Seikika v0.17.0 | Backstage v1.58.0 |
|---|---|---|
| `readyS` | 1.11 | 4.54 |
| `catalogReadableS` | 2.58 | 44.78 |
| `rssIdleMb` | 98.3 | 433.0 |
| `rssLoadedMb` | 182.9 | 790.0 |
| `recoveredS` | 0.89 | 3.62 |
| `getRps` (p95 ms) | 12,251 (2.46) | 2,329 (10.52) |
| `listRps` (p95 ms) | 2,548 (12.86) | 196 (122.95) |

**Cold reads, the new measure, go the other way.** `measure.py once_each` fetches each URL exactly
once with the same curl client for both arms; `uncached()` empties Seikika's per-snapshot decision
cache between turns by retitling a system (`forget`), so every read authorizes from scratch:

| Fact | Seikika v0.17.0 | Backstage v1.58.0 |
|---|---|---|
| `getUncachedRps` (p95 ms) | 1,323 (19.44) | 2,609 (9.25) |
| `listUncachedRps` (p95 ms) | 13.1 (1,452.32) | 498.2 (63.02) |

Backstage is about 2× faster on a cold single-entity get and about 38× faster on a cold filtered
list at 10k. The gap is Seikika's authorization: the first read of each decision after a catalog
change pays the full OpenFGA check, and a 10k filtered list checks many. Warm, the same list serves
13× faster than Backstage; cold, it is far slower. The cache makes the steady state fast and the
first touch after any change slow.

**Two instances on one database (new).** Both products serve from two instances pointed at one
Postgres: `multiInstanceServes` is true for each, and the second instance is readable within about
0.07 s of the first. When one instance is killed, the survivor keeps serving; Seikika reflects a
catalog change on the survivor in 0.65 s against Backstage's 13.5 s. This is a new area, reported,
not yet a scored rule.

### Round 3: Seikika at `581be50`

| Fact | Size | Seikika min / median / max (n) | Backstage min / median / max (n) |
|---|---|---|---|
| `readyS` | 1000 | 0.9 / 0.92 / 0.93 (5) | 3.24 / 3.3 / 3.33 (5) |
| `catalogReadableS` | 1000 | 1.53 / 1.54 / 1.55 (5) | 6.27 / 6.43 / 6.48 (5) |
| `rssIdleMb` | 1000 | 89.4 / 89.8 / 90.7 (5) | 439.0 / 451.8 / 453.4 (5) |
| `rssLoadedMb` | 1000 | 118.9 / 125.2 / 128.2 (5) | 536.9 / 543.7 / 545.6 (5) |
| `recoveredS` | 1000 | 0.77 / 0.77 / 0.77 (5) | 2.23 / 2.25 / 2.28 (5) |
| `getP95Ms` | 1000 | 0.23 / 0.23 / 0.24 (5) | 5.81 / 5.9 / 6.32 (5) |
| `getRps` | 1000 | 145340.1 / 147346.9 / 147711.5 (5) | 3864.2 / 4088.7 / 4119.2 (5) |
| `listP95Ms` | 1000 | 1.04 / 1.05 / 1.06 (5) | 72.41 / 75.98 / 81.7 (5) |
| `listRps` | 1000 | 24014.4 / 24191.7 / 24394.0 (5) | 310.5 / 331.9 / 376.3 (5) |
| `readyS` | 10000 | 0.89 / 0.9 / 0.92 (5) | 3.21 / 3.33 / 3.39 (5) |
| `catalogReadableS` | 10000 | 2.13 / 2.15 / 2.17 (5) | 26.3 / 26.61 / 27.03 (5) |
| `rssIdleMb` | 10000 | 89.1 / 89.4 / 90.4 (5) | 438.5 / 451.5 / 453.6 (5) |
| `rssLoadedMb` | 10000 | 164.1 / 166.4 / 168.1 (5) | 803.8 / 805.7 / 849.9 (5) |
| `recoveredS` | 10000 | 1.13 / 1.13 / 1.13 (5) | 2.26 / 2.28 / 2.29 (5) |
| `getP95Ms` | 10000 | 0.45 / 0.49 / 0.53 (5) | 5.63 / 5.82 / 5.89 (5) |
| `getRps` | 10000 | 48759.5 / 56546.9 / 57953.7 (5) | 4033.2 / 4150.7 / 4245.8 (5) |
| `listP95Ms` | 10000 | 6.47 / 6.59 / 6.7 (5) | 58.29 / 59.06 / 305.81 (5) |
| `listRps` | 10000 | 3718.6 / 3789.8 / 3883.8 (5) | 116.9 / 473.6 / 482.4 (5) |

Every run of both arms passed the equivalence gate, with one digest per corpus size. One Backstage
run at 10k listed at 117 req/s with a 306 ms p95; the median is unaffected. Seikika's medians moved
by no more than run-to-run spread from round 2, apart from the 10k get (58.6k to 56.5k req/s),
which now reads 1,000 ids instead of one.

**Rounds 1 and 2 below measured Backstage's lists on empty responses** (the filter defect above).
Their Backstage `listP95Ms` and `listRps` rows are not comparable with round 3. Round 1's list loss
stands, at a smaller margin: Seikika's 198 req/s at 10k is behind the 474 req/s Backstage reaches
with real items, about 2.4× rather than 6×. That figure sets one round against another; the
adjudicator confirmed it by rerunning Backstage under round 1's conditions with the filter fixed
(432 to 482 req/s over two runs, R3.6). The fix in `916f596` took Seikika's 10k list to 3,900 req/s.

### Round 1: Seikika at `5ef6263` (Backstage lists empty)

| Fact | Size | Seikika min / median / max (n) | Backstage min / median / max (n) |
|---|---|---|---|
| `readyS` | 1000 | 0.99 / 1.0 / 1.02 (5) | 3.51 / 3.61 / 3.95 (5) |
| `catalogReadableS` | 1000 | 1.61 / 1.63 / 1.65 (5) | 6.95 / 7.14 / 8.07 (5) |
| `rssIdleMb` | 1000 | 89.3 / 89.7 / 91.6 (5) | 440.6 / 452.1 / 455.6 (5) |
| `rssLoadedMb` | 1000 | 123.0 / 124.7 / 127.6 (5) | 543.7 / 546.9 / 562.2 (5) |
| `recoveredS` | 1000 | 0.78 / 0.78 / 0.78 (5) | 2.35 / 2.48 / 2.6 (5) |
| `getP95Ms` | 1000 | 0.23 / 0.23 / 0.23 (5) | 6.98 / 7.4 / 8.48 (5) |
| `getRps` | 1000 | 141951.7 / 147854.1 / 150371.1 (5) | 3004.4 / 3183.6 / 3404.5 (5) |
| `listP95Ms` | 1000 | 11.74 / 12.36 / 13.98 (5) | 52.93 / 54.89 / 62.64 (5) |
| `listRps` | 1000 | 1777.5 / 2003.4 / 2092.7 (5) | 391.6 / 444.3 / 527.1 (5) |
| `readyS` | 10000 | 0.89 / 0.96 / 1.01 (5) | 3.35 / 3.56 / 3.73 (5) |
| `catalogReadableS` | 10000 | 2.14 / 2.22 / 2.32 (5) | 26.77 / 28.29 / 29.21 (5) |
| `rssIdleMb` | 10000 | 88.2 / 89.6 / 89.9 (5) | 451.4 / 453.0 / 454.0 (5) |
| `rssLoadedMb` | 10000 | 166.7 / 167.6 / 173.7 (5) | 781.5 / 811.8 / 879.2 (5) |
| `recoveredS` | 10000 | 1.13 / 1.15 / 1.24 (5) | 2.29 / 2.39 / 2.5 (5) |
| `getP95Ms` | 10000 | 0.46 / 0.47 / 0.48 (5) | 6.63 / 7.08 / 7.44 (5) |
| `getRps` | 10000 | 56441.7 / 57228.5 / 58523.9 (5) | 3351.1 / 3434.5 / 3594.6 (5) |
| **`listP95Ms`** | 10000 | **113.81 / 118.05 / 126.76 (5)** | 18.21 / 21.09 / 22.14 (5) |
| **`listRps`** | 10000 | **189.2 / 197.6 / 204.9 (5)** | 1153.2 / 1207.2 / 1268.9 (5) |

**The loss, as recorded then.** A filtered list of one owner's components at 10k was 6× slower than
Backstage's, while every other measure was ahead by 3× or more. Backstage's side returned no items,
so the comparison was not like for like; Seikika's own 118 ms p95 was still a defect. The cause: the filter `entity.owner == 'group:g3'`
was evaluated in CEL against every component, 10,000 evaluations per page, where Backstage's
catalog answers the same query from an indexed table.

**The fix** (`916f596`, in `crates/seikika-expr` and `crates/seikika-api`). A filter's top-level
`entity.<field> == '<string>'` conjuncts now pick candidates from an index of that declared field's
values. The index is built once per snapshot, the first time a list filters on that field. The
full filter still runs on every candidate. A redacted field is an object, never a string, so a
filter still cannot probe a hidden facet (`a_filter_cannot_probe_a_hidden_facet` passes
unchanged). The uses outside the benchmark are the MCP `query` tool, `seikika query` and the UI
catalog filter, which filter on an owner or a team. It touches no harness file.

### Round 2: Seikika at `916f596` (Backstage lists empty)

| Fact | Size | Seikika min / median / max (n) | Backstage min / median / max (n) |
|---|---|---|---|
| `readyS` | 1000 | 0.81 / 0.97 / 1.0 (5) | 3.45 / 3.5 / 3.66 (5) |
| `catalogReadableS` | 1000 | 1.44 / 1.6 / 1.63 (5) | 6.71 / 7.04 / 7.17 (5) |
| `rssIdleMb` | 1000 | 89.2 / 89.4 / 90.1 (5) | 410.9 / 450.7 / 453.5 (5) |
| `rssLoadedMb` | 1000 | 118.2 / 125.7 / 127.1 (5) | 543.7 / 546.3 / 613.8 (5) |
| `recoveredS` | 1000 | 0.77 / 0.78 / 0.78 (5) | 2.33 / 2.39 / 2.51 (5) |
| `getP95Ms` | 1000 | 0.23 / 0.23 / 0.24 (5) | 6.6 / 6.95 / 7.36 (5) |
| `getRps` | 1000 | 144079.7 / 146179.6 / 152189.4 (5) | 3224.3 / 3493.8 / 3572.9 (5) |
| `listP95Ms` | 1000 | 0.99 / 1.03 / 1.1 (5) | 51.92 / 53.19 / 58.24 (5) |
| `listRps` | 1000 | 23028.8 / 24799.8 / 25395.5 (5) | 411.0 / 438.4 / 552.6 (5) |
| `readyS` | 10000 | 0.89 / 0.92 / 1.02 (5) | 3.32 / 3.45 / 3.49 (5) |
| `catalogReadableS` | 10000 | 2.13 / 2.18 / 2.43 (5) | 26.96 / 27.2 / 28.11 (5) |
| `rssIdleMb` | 10000 | 88.4 / 89.7 / 89.8 (5) | 450.2 / 452.9 / 453.4 (5) |
| `rssLoadedMb` | 10000 | 164.6 / 175.4 / 179.3 (5) | 803.9 / 829.2 / 896.3 (5) |
| `recoveredS` | 10000 | 1.13 / 1.13 / 1.13 (5) | 2.3 / 2.31 / 2.47 (5) |
| `getP95Ms` | 10000 | 0.45 / 0.45 / 0.53 (5) | 6.36 / 6.47 / 6.8 (5) |
| `getRps` | 10000 | 53246.2 / 58576.3 / 60014.1 (5) | 3534.0 / 3687.4 / 3793.1 (5) |
| `listP95Ms` | 10000 | 5.89 / 6.01 / 6.55 (5) | 17.27 / 17.68 / 18.94 (5) |
| `listRps` | 10000 | 3487.6 / 3899.5 / 3960.3 (5) | 1251.4 / 1279.0 / 1332.5 (5) |

At 10k, Seikika's filtered lists went from 198 to 3,900 req/s, and p95 from 118 to 6.0 ms. The 1k list went from 2,003 to 24,800 req/s. No other median
moved by more than run-to-run spread.

## Static facts and single-run probes

These do not vary between runs, so they were run once per round. The table below holds **round 3's**
values, with what changed from rounds 1 and 2. **Round 4** re-measured the footprint and supply-chain
facts on the shipped 0.17.0 image, where they rise because the whole image is measured, not an early
release archive: install 225 MB (was 121), third-party packages 1,301 (was 605: more crates plus the
report UI's npm tree), known vulnerabilities 17, one high (was 5, zero high). The one high is the
OpenFGA 1.22.1 binary (GO-2026-7047, GHSA-637h-v79h-mvqf, 7.1); the `== 0` bar still fails, and the
value is still far ahead of Backstage's 80 (58 high). MCP `tools/list` is 11,602 bytes and one entity
253 bytes (Backstage 23,772 and 598); adopter files/lines, upgrade lines and rollback steps are
unchanged. Full round 4 numbers are in [results/](./results); the scored
[comparison records](../../.seikika/comparisons) stay at round 3 until the 0.18 run, so this
rehearsal does not move the ratchet.

| Fact | Seikika | Backstage | Source |
|---|---|---|---|
| Unauthenticated catalog read | 401 | 401 | surface.py |
| Forged identity header | 401 | 401 (guest sign-in 403) | surface.py |
| Unauthenticated MCP | 401 | 401 | surface.py |
| The read client deletes an entity | 405, entity still there | 403, entity still there (rounds 1 and 2, unrestricted token: 204, entity gone) | surface.py |
| MCP tools (read-only) | 14 (13) | 13 (9) | surface.py |
| `tools/list` bytes | 6,473 | 20,500 | surface.py |
| One entity over MCP, bytes | 253 | 580 | surface.py |
| Install on disk | 121.1 MB | 709.9 MB | footprint.py |
| Adopter files / lines for a first portal | 2 / 230 | 44 / 1,357 | footprint.py |
| Third-party packages | 605: 388 crates, 142 Go modules in OpenFGA, 75 npm packages in the UI (rounds 1 and 2: crates only) | 2,791 | footprint.py |
| Known vulnerabilities (high) | 5 (0) (rounds 1 and 2: 2 (0)) | 34 (16) | footprint.py, osv-scanner 2.2.4 |
| Release artifacts with provenance | 100% | 0% | footprint.py |
| Adopter lines changed per release | 0 (v0.1.0..HEAD) | 47.3 (v1.51.0..v1.57.1) | upgrade.py |
| Manual rollback steps per release | 0 (from v0.1.1) | 1.5 (9 Knex migrations over 6 releases) | upgrade.py |

Seikika's five known vulnerabilities:

- RUSTSEC-2026-0543 and RUSTSEC-2026-0555: `chrono` and `chrono-tz` are unmaintained, through
  `cel`'s default `chrono` feature. Neither is a code vulnerability. Removing them drops CEL's
  `timestamp()` and `duration()`, which rules use (for example `duration('180d')` in
  [meta-catalog.md](../../docs/design/meta-catalog.md)), so they stay until `cel` moves off `chrono`.
- GO-2026-6859 (Go standard library 1.27.3), GO-2026-6860 and GO-2026-6866 (`golang.org/x/net`
  0.60.0), in the OpenFGA 1.22.1 binary the image carries; none is rated. OpenFGA 1.23.0
  (2026-11-20) is the upgrade path, not yet taken or checked.

The rule is still ahead on value (5 against 34) and fails its own `== 0` bar. The UI's npm packages
have none.

The facts in [facts.yaml](./facts.yaml) (loopback, owner-only fields, extension isolation, offline
validate, change preview, repo scope, federation, extension language and rebuild, the twelve
capability scenarios, contributors) each carry their evidence. Round 3 judges each product as it
ships to production: Seikika's image, Backstage's create-app Dockerfile configuration. One fact is
scored in Backstage's favour: a permission rule counts as a capability although its policy is
TypeScript code, not configuration. Three were scored in Seikika's favour in rounds 1 and 2
(loopback, credential isolation, scorecards); all three are now corrected, credential isolation
after the round 3 adjudication.

### Credential isolation, round 3

Two Seikika changes made before the round 3 freeze, each for any deployment that runs connectors
beside the server (`71d8655`, `26b77f3`):

- The server makes itself non-dumpable at start, so a process of the same user can no longer read
  `/proc/<pid>/environ` or its memory (`crates/seikika-cli/tests/serve.rs`; the previous binary
  leaked a probe variable to the same test).
- OpenFGA starts with a cleared environment plus an allowlist. Its datastore URI is no longer on its
  command line, which every local user can read; it is in a `0600` file in a `0700` directory,
  removed once OpenFGA is healthy. Every call needs a preshared key minted per start, so a connector
  that finds OpenFGA's port gets 401 (`openfga_gets_no_server_credentials`).

**What still leaks (ADJUDICATION.md R3.3).** An in-image connector runs as the same user as
OpenFGA, and Seikika cannot make OpenFGA non-dumpable. The measurement VM has no Yama, so nothing
stops a same-user process from reading another's memory. The adjudicator read `/proc/<openfga>/mem`
and found the datastore password and the per-start key in OpenFGA's config text, and OpenFGA
accepted the key (200). Hosts with Yama default to `ptrace_scope=1`, which blocks this, but the image
cannot choose its host's kernel, and container hosts are unverified. So the fact is `false`, and the
rule is at parity, both failing.

Two more exposures:

- **`--database-url` on the command line.** `/proc/<pid>/cmdline` is readable by every local user,
  whatever the UID, and non-dumpable does not cover it. The harness passes the URL this way
  (`measure.py`), and `seikika serve --database-url` is documented. The image passes it in the
  environment, so it is unaffected.
- **Files.** A connector can write any file the server's user can; whether `/portal` is writable in
  the image is unverified.

A remote connector holds only its own token. Backstage runs plugins in one process with one
environment and does not claim to isolate them (its threat model). To earn the pass, a connector
must lose access to its siblings' memory (its own UID, or a Landlock domain or PID namespace), and
the canary must be rerun on the image.

**After round 3, not scored.** Each in-image connector now starts in its own Landlock domain
(`crates/seikika-api/src/confine.rs`, for every deployment with in-image connectors), and `serve`
warns when the database URL is on its command line. A canary connector under `seikika serve` on the
measurement VM, which has no Yama, opened OpenFGA's `/proc/<pid>/mem` and `environ` before the
change, and is denied both after it; `a_confined_connector_cannot_read_a_sibling` tests the same,
and CI requires Landlock for it. This ran on the binary, not the image, and the fact stays `false`
until a round reruns the canary on the image.

### Credential isolation, round 4 (on the image)

Round 4 reruns the canary on the shipped image, which is the round 3 reopen condition, so the fact
is scored again. [sandbox.py](./sandbox.py) builds an operator image (`FROM
seikika-local:0.17.0`, `COPY portal/`) with two hostile Perl connectors, plants a PAT, the database
password and each connector's own token as `CANARY-*` secrets, and reads what each connector can
reach from inside the server's confinement. It runs the identical probe outside the sandbox
(`docker exec env -i`) as a control.

Inside the image (`results/sandbox.json`): both connectors leak **nothing** (`leaked: []`), open no
sibling's `/proc` memory (`opened: []`), can write no file (`writable: []`), and every OpenFGA port
they find answers 401 without the per-start key. The control, run outside the Landlock domain, leaks
five secrets (both connectors' memory and environ, and OpenFGA's memory) and opens four binaries'
`/proc`. So `extensionCredentialIsolated` is **true** for Seikika in round 4, against Backstage's
`false` (one process, one environment, no isolation claim), and security moves to 3 / 5 / 0.

**Limit, stated plainly.** The image's confinement is `best-effort` by default: each connector
starts in its own Landlock domain, which denies sibling memory and the OpenFGA key as shown, but
Landlock needs a kernel that supports it (Linux ≥ 5.13; the measurement VM is 6.18). On a host
without Landlock, `best-effort` leaves the connector unconfined and the control's leaks return.
`SEIKIKA_CONNECTOR_CONFINEMENT=required` makes the server refuse to start a connector it cannot
confine, which is fail-closed but is not the image default. The pass is earned on a Landlock host,
which is the common modern-Linux case; an operator on an older or sandboxed kernel should set
`required` or accept that the fact does not hold there. This caveat is the honest counterweight to
scoring the rule a pass.

## Deviations from the pre-registration

- **Bars written after the smoke rounds.** The README gives no bar ("—") for adopter files and
  lines, upgrade lines and third-party packages. The scorecards set ≤ 10 files, ≤ 500 lines,
  ≤ 10 upgrade lines, ≤ 1,000 packages and `knownVulns == 0`, and a community bar of ≥ 10
  contributors. These bars decide pass or fail only. Both products have a value on each of those
  rules, so the values decide the standing, and no standing depends on them.
- **The scorecards, `snapshot.py` and `facts.yaml` were not frozen in rounds 1 and 2.** They were
  written during round 1. Round 3 froze all three (`e66526c`, `581be50`) before it ran. `facts.yaml`
  decides 24 of the 48 rules.
- **Extensibility is its own scorecard.** The README counts extension cost inside capabilities; the
  scorecards split it out. Capabilities is behind either way, and the verdict counts eight factors.
- **A rule falls back to outcomes when a value is missing**, as D01M857ZB468ZM2YS6GNSEG6YB9 says;
  the README said a missing value is unknown. No rule in this run lacks a value on either side.
- **Two harness YAML files were reformatted after rounds 1 and 2** (`yamark format`, D97). Both
  parse to the same data as at `dfeeea4`. After round 3, the same was done to the frozen standard
  and the two snapshots that `snapshot.py` wrote. All three parse to the same data as at `581be50`.
- **Round 2 follows a product change made after round 1's results**, and round 3 follows three
  more: the two credential isolation changes (`71d8655`, `26b77f3`), and `5968a55`, which narrows a
  filter by field index only when `kind` names exactly one kind and never on `id`. The protocol
  allows these when a change names a use outside the harness and touches no harness file (P5).
- **`facts.yaml` changed after round 3**, to score `extensionCredentialIsolated` as the round 3
  adjudication found it (`false`). The records were regenerated from the same raw results with
  `snapshot.py`; no other fact changed. The change goes against Seikika.
- **Round 3 changed the harness after seeing results**: the equivalence gate, spread reads, the list
  filter, the production config, equal log levels, the read-only token, wider supply chain and
  upgrade window. Each answers a finding of the adjudication; each moves a measure toward Backstage
  or toward like-for-like.
- **Round 4 is a rehearsal, three reps not five, on 0.17.0 against an unpublished 0.18.** Its medians
  are indicative; the scored round is the 0.18 run, which is the same two commands
  ([prepare.sh](./prepare.sh), [run.sh](./run.sh)) once PR 815 publishes. Round 4 adds three measures
  (cold reads, two instances on one database, the canary on the image), reruns the round 3 reopen
  condition for credential isolation, and measures install, packages and vulnerabilities on the
  actual image rather than on early release archives. Two of those changes go against Seikika (the
  cold-read loss is now visible; install and package counts rose because the image is measured whole,
  not a tiny early build), and one goes for it (credential isolation passes on the image).
- **The image was built locally, not pulled.** The registry (`ghcr.io/seikika/seikika`) is
  unreachable from this session, so `prepare.sh` builds the image from the release tag's own
  Dockerfile over the release archives, substituting `buildpack-deps:bookworm-scm` for
  `debian:bookworm-slim` plus `apt` (the Debian mirror is blocked behind the proxy). The binaries and
  OpenFGA version are the release's; only the base-layer provenance differs, which does not affect
  any measure here.

## Not measured yet

- F2: wall time from a clean VM to a first portal, and bytes downloaded for Backstage (no clean
  image pinned).
- F5: commit-to-visible freshness through each product's pull mode. `catalogReadableS` covers only
  the first ingest.
- F11: the reference extension's lines of code.
- F13: calls and bytes to answer the 20 scripted questions.
- F12 federation: neither product federates; Seikika's is designed, not built (D68).
- Multi-replica behaviour under load: round 4 serves two instances on one database and measures
  survivor failover, but both arms still run on one VM, so this is not a true multi-host test.
