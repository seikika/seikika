# Assessment trust: guarded decisions, checkable verdicts, findings that close

*Status: decided for guards (D01M92BWVB63N28XT73VD7BR2V0); the rest is being built on a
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
| Editing a rubric orphans its verdicts | Criteria are fingerprinted one by one; a renamed criterion names what it replaces | 4 |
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

## 7. What the clean-room design changed

| Its proposal | Here | Why |
|---|---|---|
| ADR guards in the decision's front matter, deterministic first, scoped judged guards, coverage rule (§3.7) | Adopted, with guards in `.seikika/guards/` | Decision files are never edited |
| Promotion of stable judged guards to deterministic checks | Adopted as guidance | Needs verdict history per guard before it can be automated |
| Seeded regressions as a success measure (M9) | Adopted, as tests | |

## Sources

- [The clean-room assessment design](../clean-room-assessments.md) and its own sources.
- The review of the rubric and assessment system that preceded it, recorded in the
  [research log](../research-log.md).
- `crates/seikika-connect/src/assessment.rs`, `crates/seikika-cli/src/assess.rs` and
  `crates/seikika-cli/src/lifecycle.rs` for the assessment records and staleness.
