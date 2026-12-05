# Assessment trust: guarded decisions, checkable verdicts, findings that close

*Status: decided for guards (D01M92BWVB63N28XT73VD7BR2V0), quotes
(D01M92BWVDKYNJ0Z8V319RV4E96) and revisions (D01M92BWVFY8EDK7BBMXPY80K1G); the rest is being built on a
long-running branch, and §8 records what is built. This document is about the box: how Seikika
remembers agents' judgements, decides when they still hold, and reports what they found. The
judging itself stays with the developer's own agent (D79). It is a maintainer SDLC design first,
proven on Seikika for Seikika, and its record shapes are the ones operators get. It adopts parts of
an outside [clean-room design](../clean-room-assessments.md), written without this repository; §7
says what was adopted and what was not.*

---

## 1. Conclusion

**Judgement is only as good as what checks it.** A review of the rubric and assessment system found
five problems: most verdicts were stale, renaming a criterion orphaned every verdict, findings had
no owner or way to close, decisions were checked only for form, and whole kinds had no rubric. A
clean-room design reached the same fixes and added one area Seikika lacked: measuring whether the
judges can be trusted. This design closes the five problems in that order of risk.

| Problem | Fix | § |
|---|---|---|
| A decision can regress unnoticed | Guards: what each decision forbids and the check or criterion that catches it | 2 |
| A verdict can't be checked against what it read | Verdicts quote their evidence; `assess check` finds each quote in the cited file | 3 |
| Editing a rubric orphans its verdicts | Criteria carry revisions; rewording keeps verdicts and a renamed criterion names what it replaces | 4 |
| Findings have no owner and never close | Findings are records with an id and an owner, closed only by a fresh pass or a waiver that expires | 5 |
| Nothing says how far to trust an assessor | Assessors are identified; rubrics carry calibration cases an assessor must agree with | 6 |
| Skills and rules had no rubric | `skill-quality` and `rule-quality`, built with the above from their first commit | 6.3 |

## 2. Decisions are kept by guards

A **guard** is one thing a decision forbids, stated as what must stay true, and what catches a
change that breaks it (D01M92BWVB63N28XT73VD7BR2V0). Guards live in `.seikika/guards/*.yaml`,
because decision files are never edited, and the workspace connector reads them as
`DecisionGuard` entities.

| Basis | What catches a breach | Cost per change |
|---|---|---|
| `measured` | A check CI runs: a test file, a validate code | None beyond CI |
| `judged` | A criterion of a PR assessment route (`.seikika/assessment-pr.json`): a change to the route's paths must answer it | One assessment |
| `unguarded` | Nothing; the guard says why | None, and nothing is caught |

Measured comes first. A judged guard is for what no check can decide, such as whether core code
depends on a kind's meaning. When its verdicts stop varying, it is a candidate for a measured one.

Two maintainer scorecards hold guards to account:

| Scorecard | Kind | Rules | Ratchet |
|---|---|---|---|
| `maintainer-decision-guard` | DecisionGuard | `names-the-breach` (a decision id and a statement), `catches-something` (the basis has its check, route or reason), `resolves` (the files exist, CI runs the check, the policy names the criterion) | New guards must pass |
| `maintainer-decision-coverage` | Doc, decision records only | `has-a-guard` | New decisions must arrive guarded; older ones are covered as they are touched |

### 2.1 The reserved-kind decisions

The first guards hold the four reserved-kind decisions (D01M91JBXQ58ZQ5ECCKPE4DJB9W,
D01M91JBYV2Z4TGTJ6YQ1XVXJ61, D01M91JBZYCJTWTDF6KFTVT5YPK, D01M91JC11SHN4M9K4K4T60AV3Q).

| Guard | Basis | Where |
|---|---|---|
| Exactly the thirteen decided kinds | measured, `reserved.count` | `reserved::contract` |
| Every kind and field typed and described | measured, `reserved.undescribed` | `reserved::contract` |
| No released field or relation removed unless deprecated first | measured, `reserved.removed` | `reserved::contract` against `reserved/released.json` |
| No released field retyped or relation retargeted | measured, `reserved.retyped` | `reserved::contract` |
| The reserved kinds' file declares kinds only | measured, `reserved.judgement` | `reserved::contract` |
| Reads of a deprecated field warn | measured, `reserved.deprecated` | `seikika validate` |
| No portal redeclares a reserved kind, or binds one the core feeds | measured, `reserved.redeclared`, `reserved.bound` | `seikika validate` |
| Membership tuples only for the model's types; interaction relations emit none | measured | `reserved/authz.rs` tests |
| A kind is reserved only when core code depends on its meaning | judged, `needed-by-core` | route `reserved-kinds` |
| Reserved fields are facts; packages judge | judged, `facts-not-opinions` | route `reserved-kinds` |
| Operators arrange pages but don't reword the shipped questions | judged, `pages-keep-questions` | route `reserved-kinds` |

`reserved/released.json` is the shape a release promises: each kind's fields with their types and
deprecation, and its relations. Version Packages rewrites it whenever it changes the Cargo version,
so a field can be added and renamed freely until a release ships it, and then only expanded,
deprecated and, in a major release, removed. Descriptions and feeds are not part of the shape.

**Measuring the guard.** Seeded violations in `reserved::contract`'s tests make each forbidden
change on a copy of the shipped file: a fourteenth kind, a dropped kind, a removed field (and the
same field removed after its release deprecated it, which passes), a retyped field, a retargeted
relation, a scorecard in the core, an undescribed field. Each must be caught, and a described new
field must not be. This is the clean-room design's measure M9, seeded regressions, made executable.

## 3. Verdicts quote their evidence

A **quote** is text a verdict rests on, copied from a repository file, with the line it starts on
or spans (D01M92BWVDKYNJ0Z8V319RV4E96). Citations prove a file exists; a quote proves the verdict
read it, and a reader, or a check, can find one without opening every file.

```yaml
verdicts:
  - criterion: names-the-breach
    verdict: pass
    reason: The guard states the forbidden change in one sentence (.seikika/guards/reserved-kinds.yaml).
    quotes:
      - {path: .seikika/guards/reserved-kinds.yaml, line: 12, text: "The core reserves exactly the thirteen kinds"}
```

| Question | Answer |
|---|---|
| When does a quote hold? | The file is inside the checkout, the text occurs in it verbatim with whitespace runs counted as one space, and the text is at least 8 characters. `line` locates it for a reader and isn't checked: unrelated edits shift lines, and only an edit that removes the text may falsify the verdict |
| Where are paths from? | The checkout: the nearest directory with `.git` at or above the portal |
| Who checks? | `seikika assess check` refuses a current assessment whose quotes don't hold. `seikika assess refresh` refuses to re-pin a stale one whose quotes moved, since a re-pin claims every verdict still holds. The workspace connector records `unverifiedQuotes` and `unquoted` |
| Are they required? | Per rubric, `requireQuotes: true`. Turning it on changes the rubric's version, so assessments go stale rather than invalid |
| How are they scored? | `meta-assessment` `quotes-hold`, at bronze, the ratcheted floor |
| What stays judgement? | Whether the quoted text supports the verdict. Seikika calls no model (D79) |

A stale assessment is not held to its quotes in `assess check`: the change that made it stale may
have moved them, and staleness already reports it. The clean-room design's *drifted* state (§3.3
there) would use quotes to tell a stale verdict whose evidence is untouched from one whose evidence
moved; `refresh` is the first use of that idea, and §4's per-criterion pins carry it further.

## 4. Criteria carry revisions

A rubric whose criteria all carry a `revision` is versioned criterion by criterion
(D01M92BWVFY8EDK7BBMXPY80K1G). A verdict records the revision it answered, so the rubric can be
edited without discarding the judgement already made with it.

```yaml
criteria:
  - name: reader-fit            # renamed from audience-fit: its verdicts carry over
    replaces: [audience-fit]
    revision: 2                 # raised: the question now asks about a second reader
    question: Does the page serve the reader it names, and a newcomer to the topic?
```

| Edit | Verdicts | Class in `assess impact` |
|---|---|---|
| Reword the question or guidance, same revision | Kept; a reviewer checks the meaning held | `reworded` |
| Rename, old name in `replaces` | Kept, and recorded under the new name | `renamed` |
| Raise the revision | That criterion is due | `revised` |
| Add a criterion | That criterion is due | `added` |
| Remove a criterion | Its verdicts are retired, not errors | `removed` |
| Any edit to a rubric without revisions | Every criterion is due | `rewritten` |
| Lower a revision | Refused | `invalid` |

A due criterion and a retired verdict are not errors, so no rubric edit invalidates an assessment;
`assess check` reports it stale until its due criteria are answered. The rubric's hash covers only
meaning (each criterion's first name, revision and evidence fields), and lifecycle pins use
`criterion/v2` on the same terms. The workspace connector records `dueCriteria` on each Assessment,
and `rubricCurrent` means none is due; meta-scoring's review states accept it.

**Rewording is the judged part.** Whether a new wording still asks the same thing is a judgement,
so it goes to a reviewer: the PR route `rubric-wording` runs `seikika assess impact .seikika
--changed-since origin/main` and asks whether every `reworded` criterion kept its meaning. The rest
is measured.

**Adoption is free.** Verdicts without a revision answered the first, so adding `revision: 1` to
every criterion makes nothing due. This repository's rubrics adopted it in the change that built it,
except the release retrospective's lifecycle rubrics, whose per-criterion pins would all change.

## 7. What the clean-room design changed

| Its proposal | Here | Why |
|---|---|---|
| ADR guards in the decision's front matter, deterministic first, scoped judged guards, coverage rule (§3.7) | Adopted, with guards in `.seikika/guards/` | Decision files are never edited |
| Promotion of stable judged guards to deterministic checks | Adopted as guidance | Needs verdict history per guard before it can be automated |
| Seeded regressions as a success measure (M9) | Adopted, as tests | |
| Evidence quotes verified verbatim at their span (§3.1, §3.2 step 5) | Adopted, verified in the file rather than at a span, whitespace squeezed; `line` only locates | A span check fails on every edit that shifts lines, and a repository changes under its assessments constantly; input digests are the subject hash Seikika already has |
| A failed verification makes the judgement invalid | Adopted for current assessments | A stale one's quotes may have moved with the change that made it stale |
| Stable criterion ids, semantic change classes, editorial changes keep verdicts (§3.4) | Adopted as `revision` and `replaces`, opt-in per rubric | Seikika already had names; a revision count says what a version number would without a second identifier |
| Re-run the changed rubric on sample cases before merging (§3.4) | Replaced by `assess impact` plus a judged criterion | Seikika calls no model (D79); the reviewer's agent judges rewordings |

## 8. What is built

| Part | Where | Checked by |
|---|---|---|
| Guards and coverage (§2) | `.seikika/guards/`, `.seikika/standards/guards.yaml`, workspace connector `decision-guard` records | `.seikika/tests/standards.test.yaml` |
| Reserved-kinds contract (§2.1) | `crates/seikika-model/src/reserved/contract.rs`, `reserved/released.json`, `reserved.deprecated` in `validate` | its seeded violations; `crates/seikika-model/tests/reserved.rs` |
| Quotes (§3) | `quote_problems` in `crates/seikika-connect/src/assessment.rs`; `assess check`, `assess refresh`; `requireQuotes`; `quotes-hold` | its tests; `crates/seikika-cli/tests/assess.rs` |
| Revisions (§4) | `revisioned`, `due_criteria`, `canonical` in `crates/seikika-connect/src/assessment.rs`; `assess impact` (`crates/seikika-cli/src/assess/impact.rs`); `rubric.revision`, `rubric.replaces`; route `rubric-wording` | their tests; `crates/seikika-cli/tests/assess.rs` |

## Sources

- [The clean-room assessment design](../clean-room-assessments.md) and its own sources.
- The review of the rubric and assessment system that preceded it, recorded in the
  [research log](../research-log.md).
- `crates/seikika-connect/src/assessment.rs`, `crates/seikika-cli/src/assess.rs` and
  `crates/seikika-cli/src/lifecycle.rs` for the assessment records and staleness.
