# Meets campaign batch 08

Maintainer SDLC. The [20 subjects](cohort.txt) cover example and starter scorecards, meta standards, lifecycle reviews, the MCP user surface and comparison scorecards. The explicit cohort started at zero passing, with 163 of 375 passing overall.

## Assessment and repair

Stage review freshness now checks the stage declaration and its rubric. A fixture keeps the declaration unchanged, records a prior rubric hash and confirms that the stage review becomes stale. A separate fixture verifies staleness after a declaration change. The 172 portal tests and the ratchet passed. The campaign reached **180 of 375**, with **17 of 20** passing in this cohort and all earlier passes retained.

The remaining work includes outdated refresh guidance and federation claims, and an unverified historical rubric aggregate. The comparison reviews keep frozen benchmark results distinct from the current implementation.

## Retrospective

The CLI already checks subject and rubric versions. Three advisory cards independently calculated freshness from the subject hash. Align crate and testing-contract review freshness with the stage fix and the existing rule and scorecard checks. Replay with the same scope and add fixtures that keep the subject hash current while changing the rubric version.

## Framework change and replay

Stage, crate and testing-contract reviews now use the same version checks as rule and scorecard reviews. A matching subject with a stale rubric is rejected in each fixture. Existing complete assessments without a rubric hash retain the legacy freshness behavior. The portal and both example manifests validated, and all 173 self-portal tests and the final ratchet passed.

The queue replay was byte-identical at 26,880 bytes. The manifest matched its digest and the exact seventeen passing IDs. The [cohort outcomes](outcomes.csv) record two repairs and one evidence request. Both live campaign runs skipped the runner and GitHub Actions connectors.
