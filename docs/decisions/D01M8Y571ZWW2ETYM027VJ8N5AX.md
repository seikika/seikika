---
id: D01M8Y571ZWW2ETYM027VJ8N5AX
decided: 2026-12-03T15:00:00Z
---

# Standards are graphs: judgement at the root, checks at the leaves

## Decision Outcome

**A portal's standards form a graph: portal → tracks → scorecards → rules, with rubrics on kinds
and campaigns over scorecards. Agent judgement is spent as near the root as still gives a finding
one place to act. Deterministic checks sit at the leaves. Four changes follow:**

1. **Rules are judged as parts of their scorecard.** `rule-quality` and `review-rule` are removed,
   along with 287 committed per-rule assessments. `scorecard-quality` now asks its four rule
   questions (`rules-measure-intent`, `hard-to-game`, `fixes-lead-to-pass`, `levels-justified`)
   about the scorecard's rules, naming each rule that fails. Its other two criteria are
   `one-concern` and `covers-the-concern`. A full refresh costs 61 × 6 = 366 verdicts instead of
   1,148 for rules plus 244 for scorecards. A scorecard's hash covers its rules' definitions, so an
   edit to a rule stales one assessment, not one per rule. The rule level keeps only deterministic
   checks: `meta-rule`.
2. **Candidates for determinism are found deterministically.** `seikika describe portal` scans
   each rubric criterion's question for something a rule or tool could decide: something present,
   a count or limit, a pattern, a field the subject kind already has, or a tool's output.
   - The result goes in `deterministicCandidates`.
   - A judgement word in the same question (intent, adequacy, whether assessors agree) demotes the
     signal to a hint, in `determinismHints`.
   - `meta-rubric/judgement-only` (silver) fails on any candidate. A wrong signal is waived with a
     decision.

   `rubric-quality` and `scorecard-quality` pass it on their own criteria, pinned by a test, so the
   rubric for rubrics passes its own determinism check. This follows GitHub Agentic Workflows'
   audit, a rule-based detector that flags agentic steps a script could replace, and SlopSift: rules
   generate candidates, and a model or person judges them.
3. **Editing a rubric reports its assessments as due; it doesn't fail them.**
   - An assessment pinned to an older rubric hash is stale. `assess check` no longer holds its
     criteria to the current rubric.
   - A rubric's `assessments` and `refreshVerdicts` count every valid, unambiguous committed assessment, whichever rubric version it answered.
     `currentAssessments` counts those on the current version, which are what `alwaysPass` reads.

   Before this, a change to a rubric's criteria had to re-assess every subject in the same change,
   or `assess check` failed.
4. **The root question is asked once, over a rollup.** `seikika describe portal` emits one
   `portal` record per portal, built from its child records and the committed results. The record
   carries nodes per family, families with no scorecard, tracks with their goal documents, rubrics
   with their cost and findings, judged kinds' parents, waivers, campaigns and meta-card levels.
   - `meta-portal` decides the structural part: every family is scored, no rubric sits under a
     judged parent, and re-judging the portal fits `portalVerdictBudget` (1,000).
   - `portal-quality` asks only the five questions a reader of the whole can answer.
   - `seikika assess brief portal:<name>` is the operator's root assessment.
   - The root's hash covers what those questions read: kinds and relations, scorecards' and
     rubrics' kinds, criteria names, goal links, campaign dates and waivers. It doesn't cover rule
     text, fixtures, scores or assessments, so judging the root, or anything under it, never makes
     it due again.

## Decision Drivers

**Why.** Judging a parent covers its children in one verdict that still names the child to fix. A
rule decides its leaf for nothing and always agrees with itself. The measured cost of judging
rules one by one was the largest rubric in the portal. Its own `rubric-quality` assessment failed
`right-grain`, and `meta-rubric/within-budget` failed it too.

## More Information

**Status:** ✅ amends D01M7WHQA9G0000000000000000 (D79), which judged rules with `rule-quality`
through `review-rule`, and builds on D01M8XJEK8YFTC5R51AKQA6P33X

**Where:** [design/standards-graph.md](../design/standards-graph.md) ·
[packages/meta-scoring](../../packages/meta-scoring/README.md) ·
`crates/seikika-cli/src/determinism.rs` · `crates/seikika-connect/src/assessment.rs`
