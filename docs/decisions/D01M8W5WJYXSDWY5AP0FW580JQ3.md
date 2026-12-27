---
id: D01M8W5WJYXSDWY5AP0FW580JQ3
decided: 2026-12-02T20:07:00Z
---

# Agreement between assessors is out of scope for the meta standards

## Decision Outcome

The meta standards check that a rubric can be used: described, used, guided and illustrated
with examples. They do not measure whether independent assessors agree. Calibration (M2 in
[meta-standards-review.md](../design/meta-standards-review.md): two independent assessors, kappa
per criterion) is dropped from the roadmap, and the `scorecard-quality` criterion
`no-obvious-gap` no longer counts its absence against `meta-rubric`.

Every meta rule and scorecard stays. The cost was the reason: measuring agreement needs a second
assessor on every subject, which is the review work that burns tokens during rapid development
(D01M8VWHQNYQF2KWY07D1WS0X6V), and a single agent session can't supply an independent one. The
word-count floors on `guided` and `discriminates` remain what they are, a lexical floor that
generic prose can pass, and their `hard-to-game` verdicts stay fail for that reason. A team that
wants the measurement can add it as its own rule.

Narrows [D01M8T3DM5SCP2P655X354E65MY](./D01M8T3DM5SCP2P655X354E65MY.md). See
[scorecards for scorecards](../design/scorecards-for-scorecards.md).
