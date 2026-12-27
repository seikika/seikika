---
id: D01M92BWVB63N28XT73VD7BR2V0
decided: 2026-12-05T06:00:00Z
---

# Decisions are kept by guards: measured first, judged where no check can decide

## Context and Problem Statement

This adopts §3.7 of the [clean-room assessment design](../clean-room-assessments.md). It builds on
[judgement is pushed](./D01M7WHQA9G0000000000000000.md) (D79) and
[cited decisions exist](./D01M7WMSMS30000000000000000.md) (D84). The design is
[assessment-trust.md](../design/assessment-trust.md) §2.

**Problem.** Decisions were checked only for form: a cited id had to name a file. Nothing noticed
when code drifted from what a decision said. The reserved-kind decisions forbid a fourteenth kind,
a field removed or retyped in place and thresholds in the core, yet `kinds.yaml` was scored by
nothing.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What is a guard? | One thing a decision forbids, stated as what must stay true, and what catches a change that breaks it |
| Where do guards live? | `.seikika/guards/*.yaml`, one entry per guard naming the decision id. Decision files are never edited, so their guards can't live in them |
| What can catch a breach? | `measured`: a check CI runs (a test file, a validate code). `judged`: a criterion of a PR assessment route in `.seikika/assessment-pr.json`, so a change to the guarded paths must answer it. `unguarded`: a stated reason nothing can |
| Which comes first? | Measured. A judged guard costs an assessment on every change in scope, so it is for what no check can decide. A judged guard whose verdicts stop varying is a candidate for a measured one |
| How is a guard held to account? | `maintainer-decision-guard`: it names its decision and a statement, its check exists and CI runs it, or the policy file asks its criterion. New guards must reach its level |
| How is coverage held to account? | `maintainer-decision-coverage` on decision records: every decision has a guard. New decisions must arrive guarded; older ones are covered as they are touched |
| How is a guard measured? | By seeded violations: each breach the decision forbids, made on a copy of the guarded file, must be caught by a test |
| The first guards | The four reserved-kind decisions: `reserved::contract` checks the decided list, types and descriptions, and the released shape (`reserved/released.json`, written at each release); `validate` warns about reads of deprecated reserved fields (`reserved.deprecated`); three criteria of the `reserved-kinds` route judge the rest |
