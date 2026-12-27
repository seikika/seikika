---
id: D01MA2Q3P580S5HSE10AZF0K7Q7
decided: 2026-12-17T19:24:00Z
---

# Reuse evidence across checks and reviews

## Decision Outcome

Seikika maintainers own the reader. A portal operator chooses which evidence to admit.
Let an assessment consume the same [pinned observations](D01MA2HE135BKQ76GT8Q2Q7FKBG.md)
as an offline report. Require an independent plan digest and source state. Keep the criterion
input identity separate from the observation attempt so replay never counts as a second vote.
The [replay test](../../crates/seikika-cli/tests/observations.rs) counts producer executions
and rejects a changed plan.

## Decision Drivers

A package already [proves its definitions with fixtures](D01M99N8QYMHMHDV1N7H97AV9EZ.md).
Let it also publish [cited judgments](../../packages/meta-scoring/reviews.json) of its own
scorecards and rubrics. A clean portal previously needed to repeat 21 reviews before asking
whether its own standards served its goals. Opt in per trusted include. Preserve author,
uncertainty and adverse findings. Give a local judgment precedence even when stale. The
[starter tests](../../crates/seikika-cli/tests/init.rs) exercise changed definitions,
foreign subjects, duplication and broken citations.

## Pros and Cons of the Options

Exempting the package would hide defects. Copying assessments into each portal would
disconnect them from their source on upgrade. Running inference during scoring would make
reproduction depend on the provider. Keep provider access with the operator and require
review of suggestions before accepting a judgment. Reopen if a change to a measured input
or definition leaves an inapplicable verdict current, or an imported judgment can displace
local dissent.
