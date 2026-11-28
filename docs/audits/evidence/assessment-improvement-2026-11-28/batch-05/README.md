# Meets campaign batch 05

Maintainer SDLC. The [20 reviews](cohort.txt) cover crate quality, dependencies, docs, examples and the public site. Each started below Meets. The shared-rubric queue recorded **0 of 20** selected and **136 of 375** overall and emitted 127,620 bytes.

## Assessment and repair

- Example link checks now parse Markdown. A titled or referenced link provides a target, and a link inside a code sample stays out of the prose checks.
- Design documentation status banners must have a value. The scanner preserves existing Status, Implemented and Layer banners with content.
- Reviews distinguish obsolete blank-documentation claims from remaining public API reachability and source-metric questions. Those claims need current evidence or a different fix.

The 103 workspace-connector tests and 171 portal tests passed. The ratchet found no regressions and excluded unknown outcomes from comparison. The runner and GitHub Actions connectors were skipped. Meets increased to **152 of 375**, with **16 of 20** in this cohort and every previous pass retained.

## Retrospective

The new queue verified the count without a separate join. Producing the per-entity outcomes still required reading the 1,923,311-byte report, because the work queue drops passing rows. Keeping the actual passing IDs for an explicit selection would let the next review retain a machine-readable outcome for each selected subject and spot a swapped pass at an unchanged total. Keep unfiltered campaigns small by limiting the added list to explicit selections.

## Framework change and replay

The 32,688-byte replay included exactly the 16 passing IDs and four pending rows. Those IDs matched the ratchet's campaign evidence, and removing the new field reproduced the earlier JSON exactly. The [per-subject outcomes](outcomes.csv) can now be reconstructed directly from that queue. The CLI regression verifies that a presentation limit preserves the IDs and that a whole-campaign queue carries the counts alone. Clippy, 48 CLI unit tests and 10 CLI integration tests passed. Reference portal validation reported zero errors.
