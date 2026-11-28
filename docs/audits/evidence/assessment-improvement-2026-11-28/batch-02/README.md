# Meets campaign batch 02

Maintainer SDLC. The [frozen cohort](cohort.txt) covers connector, npm package and JSON Schema standards. The new file selector collected all 20 briefs once from the clean `481d7fed` checkout. That run took 18.0 seconds and emitted 159,060 bytes. It started with 102 of 375 campaign items passing and no passing items in this cohort. [Batch 01](../batch-01/README.md)

## Assessment and repair

- Connector test evidence now counts attributed Rust functions. A source comment no longer contributes a test.
- Package evidence now requires nonblank command values and recognizable lockfile versions. This closes empty placeholders. Workspace membership and CI execution remain separate review concerns.
- Schema reference checks now include dynamic references and recognize an empty reference to the current document.

All 100 workspace-connector tests and 170 portal checks passed. The ratchet caught an uncited actionable criterion in the lockfile review. The cited source was added and the ratchet rerun without regressions. The [cohort results](outcomes.csv) show **11 of 20** passing and **nine current repair items**. Meets reached **113 of 375** with all 102 prior passes retained. Both campaign runs skipped the runner and GitHub Actions connectors.

## Retrospective

The cohort file removed the wrapper used in batch 01. The queue was sufficient to select work and retrieve the original assessment evidence. For the remaining items it listed the criterion and action, but the current review's reason and suggested change still required opening separate files. This also made the missing citation harder to trace from the work list. Include current review findings and citation gaps in the queue. Verify that a stale verdict stays visible as historical status while its prior detail stays out of the current repair evidence.

## Framework change and replay

The repaired queue returned the same nine items with 11 current finding reasons and suggestions. Removing the new finding details yielded the previous JSON exactly. The focused CLI regression also confirmed that stale findings provide historical status without appearing as current repair details. The replay retained the same scope and verified the output digest.
