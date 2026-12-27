---
id: D01M92BWVM0DGQ2WAM3F7CZGK53
decided: 2026-12-05T16:00:00Z
---

# Assessors are identified, and a rubric's calibration cases say which to trust

## Context and Problem Statement

This adopts the calibration part of the [clean-room assessment design](../clean-room-assessments.md)
(§3.5). It builds on [quotes](./D01M92BWVDKYNJ0Z8V319RV4E96.md),
[criteria carry revisions](./D01M92BWVFY8EDK7BBMXPY80K1G.md) and
[judgement is pushed](./D01M7WHQA9G0000000000000000.md) (D79): Seikika calls no model, so it scores
answers an assessor commits. The design is [assessment-trust.md](../design/assessment-trust.md) §6.

**Problem.** An assessment named its assessor only loosely (`name`, perhaps `model`), and every
assessor's verdict counted the same. Nothing showed whether an assessor fails what a rubric means
to fail, or gives the same verdict twice. Research cited by the clean-room design finds both
wanting: model judges are weakest on fails and vary between runs of the same input.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Who is an assessor? | `assessorId`: its `name`, then `/model`, `@version` and `#config` when given. Two assessments with the same id came from the same harness, model and configuration. The reserved Assessment kind gains `assessorId` |
| How is one calibrated? | A rubric may name `calibration: {cases, minAgreement, minFailRecall, minStability}`. `cases` is a portal directory of case files (`description`, `facts`, and `expected`, a verdict per criterion); at least one case must expect a fail |
| How does an assessor answer? | `seikika assess calibrate PORTAL --rubric R --brief` shows the cases without their expected verdicts. The assessor commits a run to `<cases>/runs/`: its `assessor`, the `rubricHash` it answered and a verdict per case and criterion |
| What is measured? | Per assessor id: agreement with the expected verdicts as Gwet's AC1 over pass, fail and unsure; fail recall; and stability, the share of pairs of its runs that agree on a case and criterion, when it has two or more |
| Why AC1? | Verdicts are nominal, so AC1 rather than the weighted AC2. Cohen's kappa collapses when one verdict dominates, as pass does in most rubrics; AC1 does not |
| When is it qualified? | When its runs on the current rubric version meet every bar (defaults 0.6, 0.7 and 0.85). Runs on another version, or that leave a case unanswered, are listed as set aside and not counted, so a revised rubric re-qualifies its assessors |
| What does qualification change? | Assessments gain `assessorQualified`: true or false under a calibrated rubric, null otherwise. `assess check` names an unqualified assessor without failing, and meta-scoring's `meta-assessment` fails `qualified-assessor` at silver. Verdicts of an unqualified assessor still count; they are advisory, as in the clean-room design |
| What makes `assess calibrate` exit 1? | A broken set: no cases, two cases with one name, an unknown criterion or verdict, a case expecting nothing, no case expecting a fail, or a run without `assessor.name` |

## Pros and Cons of the Options

**Not adopted.**

| Clean-room proposal | Why not |
|---|---|
| A private holdout, separate from the cases rubric authors see | The cases live in the repository the assessor reads. The brief withholds the expected verdicts, but Seikika cannot stop an assessor from opening the case files. Qualification is evidence an honest assessor can do the job, not proof against a dishonest one; a portal that needs more keeps its cases outside the checkout |
| Human-adjudicated labels, and a bar relative to human–human agreement | The expected verdicts are whatever the rubric's author commits. A fixed bar per rubric is what a portal can set before it has two labellers |
| Assessor rotation, spot audits, canary re-runs, cost per case | Seikika runs no assessor. A portal that wants them schedules them in its own CI |
| Disputes as the main source of new cases | A disagreement already arrives as a new assessment by another assessor; the owner who wins it can add the case |

## Consequences

**Consequences.** A portal can now say which of its agents' verdicts it trusts and why, with
numbers it can recompute. A rubric that revises a criterion asks its assessors to answer the cases
again. In Seikika for Seikika, the first calibrated rubric is the one for skills
([assessment-trust.md](../design/assessment-trust.md) §6.3); other rubrics stay uncalibrated until
someone writes their cases.
