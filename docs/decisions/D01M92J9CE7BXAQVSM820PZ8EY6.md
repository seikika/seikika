---
id: D01M92J9CE7BXAQVSM820PZ8EY6
decided: 2026-12-05T18:00:00Z
---

# Skills get a calibrated rubric; rules stay parts of their scorecard's

## Context and Problem Statement

This completes the [assessment-trust design](../design/assessment-trust.md) §6.3. It applies
[quotes](./D01M92BWVDKYNJ0Z8V319RV4E96.md), [criteria carry revisions](./D01M92BWVFY8EDK7BBMXPY80K1G.md)
and [calibration](./D01M92BWVM0DGQ2WAM3F7CZGK53.md) to a rubric from its first commit, and keeps
[standards are graphs](./D01M8Y571ZWW2ETYM027VJ8N5AX.md).

**Problem.** The review of the assessment system found two kinds with no rubric: Skill and Rule.
`maintainer-skill` checks what a skill's files say, not whether an agent that loads it routes,
follows and stops where it should. Rules had a rubric until it was folded into `scorecard-quality`,
so they have no rubric of their own.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What judges a skill? | `skill-quality` in `.seikika/standards/skills.yaml`, on Skill: `routes-precisely`, `steps-reach-outcome`, `forbids-the-shortcut` and `evals-discriminate`. Each asks what `maintainer-skill`'s checks cannot: they find a trigger word, numbered steps, a boundary word and eval cases, not whether those are the right ones |
| What does it carry from its first commit? | `revision: 1` on every criterion, a passing and a failing example for each, `requireQuotes: true`, and `calibration` with nine cases in `.seikika/calibration/skill-quality/`, each expected verdict fixed before any assessor answered |
| When does a review go stale? | The workspace connector's skill record gains `hash`, a digest of every text file in the skill's directory, so editing the evals or a linked reference stales it too |
| How is it scored? | `review-skill`, advisory to the ratchet: `current-review` (bronze) and `no-gaps` (silver), as `review-testing` does for testing contracts |
| Who assesses? | An assessor that qualified on the cases. Seikika for Seikika's first runs came from fresh agents that saw only the calibration brief; the research log records their measures |
| Why no rubric for Rule? | Rules are judged as parts of their scorecard (D01M8Y571ZWW2ETYM027VJ8N5AX): `scorecard-quality` names each failing rule in `parts`, and each part is its own finding (D01M92BWVJ8GY2QDM4CWQ0H5RMR). A rubric on Rule would ask the same questions again, one assessment per rule, and fail `meta-portal`'s `judges-each-chain-once` |

## Consequences

**Consequences.** Skills now have a judged review with a measured reviewer. Most skills start
unreviewed; `review-skill` is advisory so that is visible without failing CI. A change to a
criterion's meaning raises its revision and asks the assessors to answer the cases again.
