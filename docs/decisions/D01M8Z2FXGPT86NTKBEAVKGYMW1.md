---
id: D01M8Z2FXGPT86NTKBEAVKGYMW1
decided: 2026-12-03T23:05:36Z
---

# Waivers end, teams can contest standards, and stage rules leave the rubric

## Decision Outcome

**Four findings of the root assessment are closed in one change
([root-findings.md](../design/root-findings.md)):**

1. **Every waiver ends.** `expires:` (`YYYY-MM-DD`) is required. Optional `until:` pins files by
   SHA-256, and optional `category: mitigated` names the `scorecard/rule` controls the waiver
   relies on. A waiver past its expiry, or whose pinned file changed, waives nothing: its rule fails
   again, the ratchet blocks, and every command prints why on stderr. `seikika describe portal`
   emits one `waiver` record per waiver. The meta-scoring package's `meta-waiver` card scores
   them:
   - `not-lapsed` (bronze);
   - `still-needed` (silver; unknown without committed results);
   - `bounded` (silver, at most `waiverMaxDays`, default 180, from its decision);
   - `mitigated-is-checked` (gold).

   The `issue-closed` exit and per-finding `findings:` fingerprints are deferred.
   This settles open question 1 of [meta-standards.md](../design/meta-standards.md).
2. **`release.yml`'s three waivers are deleted.** dist's build jobs install a SHA-256-pinned dist
   through `.github/actions/install-dist` instead of the unchecked `curl | sh` installer. Matrix
   and plan values reach shell steps through `env:`, and the dead `container:` and
   `packages_install` lines are removed. `allow-dirty = ["ci"]` keeps the patch. zizmor 1.32.0
   reports no findings, and CI fails when a pinned dist version disagrees with
   `cargo-dist-version`.
3. **Stage rules leave `sdlc-stage-quality`; stages stay the unit of judgement.** In 23 of 24
   (layer, criterion) pairs, stages of one layer got different verdicts, so judging per layer
   would not name the stage to fix. Instead:
   - `sdlc-stage/has-exit-check` (bronze) requires a listed check;
   - stage records declare `references:`, and `sdlc-stage/beyond-one-reference` (silver) requires
     two;
   - the rubric drops `beyond-one-reference` and narrows `executable-exit` to whether a listed
     check would fail.

   That leaves 5 criteria, 135 verdicts instead of 162. The `meta-rubric/judgement-only` waiver
   under D01M8Y571ZWW2ETYM027VJ8N5AX has reached its exit and is deleted. `seikika assess brief
   portal:<name>` reports `rollUps`: for each rubric on a kind with a to-one parent, how often
   siblings agree. `portal-quality` treats a rubric at or above `rollUpAgreement` (default 80%)
   as a candidate to judge at its parent. `sdlc-stage-quality` measures 5%.
4. **A portal's voice is scored.** `.seikika/rebellion-policy.json` adopts the rebellion charter
   for `portal:seikika`, with `group:maintainers` as steward and appeal owner (self-review,
   disclosed). It allows one day to acknowledge a case and seven to decide it. The root `portal`
   record adds `charter`, `charterGaps`, `cases`, `answeredCases`, `overdueCases`,
   `contestedRules` and `maxContestedPercent`. The advisory `meta-voice` card scores them:
   - `charter-adopted` (bronze);
   - `answered-on-time` (silver);
   - `rules-heard` (gold: at least one answered case, and no rule waived or rejected on more than
     `contestedRulePercent`, default 10, of its entities; Google Tricorder's bar).

   An empty journal stops at silver.

The root brief also gains `owners`, `deferredToJudgement` and `gatedBy`. It lists each
campaign's goals. `health-campaign/closes-when-met` flags a campaign every entity in scope meets.
`portal-quality` applies only within `reviewScope`. The root hash covers each waiver's reason and
exit.

## Decision Drivers

**Why:**
- Exception systems that work let an exception expire and report the finding again: Azure Policy,
  cargo-deny, Trivy, OSV-Scanner and Snyk.
- Kyverno re-checks compensating controls.
- The charter asks that affected teams can bring a defect back to the standard's author, and no
  card read the journal that records it.
- Counting what a rule can decide cuts the judged cost without losing the stage the finding
  names.

## More Information

**Not done:** `meta-voice` asks for an answered case, and none is recorded. The journal attributes
each event to the local account (`unix:<uid>`), so a case written from a shared CI or cloud
container would carry an identity no maintainer holds. The dispositions in root-findings.md §3–§5
are recorded there until a maintainer files them from their own checkout.
