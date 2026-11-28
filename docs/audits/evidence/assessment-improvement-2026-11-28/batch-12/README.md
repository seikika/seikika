# Meets campaign batch 12

The [20 subjects](cohort.txt) cover meta-assessment, connector, field, kind, rubric and scorecard rules plus the CLI and MCP operator surfaces. The cohort started at zero passing with 233 of 375 passing overall.

## Assessment and repair

The connector fixture rule counted every nonblank NDJSON line as a fixture record. A fixture with two writes to the same ID followed by a deletion could therefore satisfy the rule with an empty ingested snapshot. The portal now counts retained records with an ID and object data, grouped by connector and kind. The integration test exercises deduplication and deletion. The original assessment also cites an invalid fixture example, which still needs repair together with the six remaining cohort findings. The first ratchet, CLI tests and all 173 portal tests passed. Meets reached **246 of 375**, with **13 of 20** in the cohort.

## Retrospective

The after-repair check exited successfully despite seven open cohort repairs. Restricting the displayed action can also produce an empty queue for an incomplete scope. The existing check is useful for collection and validation. A verification step needs an opt-in exit status that represents the selected campaign outcome before display filters and catches subjects that lack an applicable rubric.

## Framework change and replay

`--require-meets` now gates a nonempty campaign scope. The unfiltered replay reproduced all 51,495 bytes of the first after-repair queue. The gated replay filtered the display to handoffs, returned zero rows, and exited 1 while preserving the 13 of 20 cohort tally. Fixture tests also exercised a fully passing scope, an empty scope, and a campaign member without an applicable rubric. The run manifests preserved the exact passing IDs and matched the output digests. The four cohort collections took 18.4–19.7 seconds each.

All 233 prior passes held. The [cohort outcomes](outcomes.csv) retain seven repairs. The ratchet, 173 portal tests, 48 CLI unit tests, 12 CLI integration tests, Clippy, CLI documentation fingerprint and operator skill validation passed. Live verification skipped the runner and GitHub Actions connectors.
