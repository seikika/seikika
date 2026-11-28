# Meets campaign batch 11

Maintainer SDLC. The [20 subjects](cohort.txt) cover rules that distinguish fresh reviews, open findings, doubts, and independently verified passes. The cohort started at zero passing with 217 of 375 passing overall.

## Assessment and repair

The assessment and scorecard doubt rules now point to the actual assessment or review file and specify what to clarify before reassessment. The stage review rules use the current self-portal command paths. The remaining findings concern old claims about the crate hash, the rubric version, and the newer independent review requirement. The first ratchet and all 173 portal tests passed. Meets reached **233 of 375**, with **16 of 20** in the cohort.

## Retrospective

A contributor conflict correctly sent a discarded review to handoff. A read-only run with a hypothetical reviewer outside the declared author list still returned `hand-off-review` and withheld the brief. The request carried a name, but the queue treated the existing review's conflict as if it were the new assignment's conflict. Keep the old conflict visible and route a named replacement with no declared overlap to a new independent review. Verify the original contributor remains blocked and the campaign outcomes stay the same.

## Framework change and replay

The scoped handoff replay retained the self-review reason. The hypothetical replacement received an independent-review brief, while the original contributor continued to receive handoff with no brief. Neither routing test wrote a verdict or changed the assessment outcome.

The cohort queue was byte-identical after the framework change. Its manifest matched the output digest and exact passing IDs. All 217 prior passes held. The [cohort outcomes](outcomes.csv) retain four repairs. The final ratchet, 173 portal tests, 48 CLI unit tests, 10 CLI integration tests, Clippy and operator skill validation passed. Live verification skipped the runner and GitHub Actions connectors.
