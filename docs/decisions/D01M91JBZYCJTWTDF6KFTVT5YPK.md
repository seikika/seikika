---
id: D01M91JBZYCJTWTDF6KFTVT5YPK
decided: 2026-12-04T22:02:00Z
---

# Meta-standards are a recommended package: the core measures, packages judge

## Context and Problem Statement

This follows from [reserved kinds](./D01M91JBXQ58ZQ5ECCKPE4DJB9W.md) and changes what
`packages/meta-scoring` holds. It keeps [scorecards are scored too](./D01M7W0J8YR0000000000000000.md)
(D71). The design is [reserved-kinds.md](../design/reserved-kinds.md) §4.

**Problem.** `meta-scoring` mixed three things: the reserved kinds' declarations, the connectors
that fed them, and its opinions of what a good scorecard, rule or rubric is. A team that disagreed
with the opinions could not fork them without also forking what a scorecard is.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| What does the core provide? | The reserved kinds and their facts: what each definition is, counts and measures of it, hashes and relations. A fact holds no threshold or judgement. `titleChars` is a fact; "a title is too long" is an opinion |
| What does a meta-standards package provide? | Scorecards and rubrics over reserved kinds, the signals its rules read, and its own tracks and campaigns. Signals are fields in the package's own namespace (`meta.*` for `meta-scoring`), added with `kindExtensions` |
| Is `meta-scoring` required? | No. It is recommended, not required. A portal may fork it under another namespace, replace it or leave it out. Without one, reserved kinds still have their entities, facts, relations and pages; the "how well-made" section is empty and left out |
| Where do signals that need code come from? | Signals CEL can express stay CEL computed fields. The rest (text heuristics over rubric criteria and rationale, and facts that name the package's own rules and cards) come from `seikika-meta-signals`, a small Rust command the package runs through a connector. It works on its own: the same command and the same output outside Seikika |
| Which fields move? | 28 of the 202 the package's kinds declared: the review-state fields that read the package's own rubrics, `Rule.fixNamesPlace` and `evidenceTracksCheck`, `Rubric.notOneQuestion`, `alwaysPass`, `deterministicCandidates` and `determinismHints`, and `Portal.gatedBy`, `metaLevels`, `atNone`, `inReview`, `deferredToJudgement` and `deterministicCandidates`. The other 174 are core facts |
| What stays the same? | Scorecard, rule and rubric ids (`meta-*`, `review-*`, `health-campaign`), so baselines and campaigns keep their history. Rules that read a moved field read `entity.meta.<field>` |
| And `Waiver`? | It is not reserved. `meta-scoring` keeps declaring the `Waiver` kind and `meta-waiver`, fed by the describer's `waiver` records through its own connector |
