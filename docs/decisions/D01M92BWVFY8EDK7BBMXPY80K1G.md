---
id: D01M92BWVFY8EDK7BBMXPY80K1G
decided: 2026-12-05T10:00:00Z
---

# Criteria carry revisions: rewording keeps verdicts, a new revision makes them due

## Context and Problem Statement

This adopts §3.4 of the [clean-room assessment design](../clean-room-assessments.md). It revises
how [an older rubric's assessments go stale](./D01M8Y571ZWW2ETYM027VJ8N5AX.md) for rubrics that
opt in, and builds on [judgement is pushed](./D01M7WHQA9G0000000000000000.md) (D79). The design is
[assessment-trust.md](../design/assessment-trust.md) §4.

**Problem.** A rubric was versioned by a hash of its whole text. Fixing a typo in one question made
every assessment made with it stale, and renaming a criterion orphaned its verdicts. Maintainers
learned to avoid editing rubrics, so wording that confused assessors stayed.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What is a revision? | A count of a criterion's meaning: `revision: N`. A verdict records the revision it answered (`revision`, 1 when absent) |
| Who opts in? | A rubric whose criteria all carry a revision. Some but not all is `rubric.revision`, an error. A rubric without revisions keeps its whole-text hash |
| What makes a criterion due? | No verdict answers it (it was added), its verdict answered a lower revision, or the rubric requires quotes and the verdict has none |
| What keeps verdicts? | Rewording the question or guidance at the same revision, reordering, and renaming with the old name in `replaces` (newest first). A verdict under an old name answers the new one, and records name criteria as the rubric does now |
| What is not an error? | A due criterion and a verdict for a removed criterion. Editing a rubric never invalidates its assessments. Two verdicts answering one criterion, or a verdict of a revision the criterion hasn't reached, are errors |
| How is a rubric versioned now? | By meaning: each criterion's first name, revision and evidence fields, with the rubric's kind, scope and subject. Lifecycle pins use `criterion/v2` on the same terms. `rubricCurrent` means no criterion is due |
| Who checks rewordings? | A reviewer. `seikika assess impact` classes each criterion's change (added, removed, renamed, revised, reworded, or rewritten for a rubric without revisions) against `--base` or the merge base of `--changed-since`, and counts the assessments made due. A lower revision fails it. The PR route `rubric-wording` asks whether every rewording kept its meaning |
| Adoption | Adding `revision: 1` to every criterion makes nothing due, since verdicts without one answered the first. This repository's rubrics adopt it, except the lifecycle rubrics, whose pins would all change |
