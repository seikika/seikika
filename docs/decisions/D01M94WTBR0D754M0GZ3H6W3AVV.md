---
id: D01M94WTBR0D754M0GZ3H6W3AVV
decided: 2026-12-06T05:21:53Z
---

# The ratchet baseline stores no skipped-only entities

## Decision Outcome

**`seikika report --update` no longer writes an entity whose row is only `{"level": "skipped"}`,
in any scorecard. An entity missing from the baseline that is skipped now is no change. A
baseline that still holds such rows is not stale for them, and `--update` drops them.** Every
pull request here adds a research log entry, and `maintainer-docs` skips research log files. So
each open branch added a line to `.seikika/results.json` next to the other branches' lines, and
whichever merged second hit a conflict: each one costs a merge of main, a rerun of `--update` and a
full CI run. This repository's baseline held 637 such rows, 506 of them in `maintainer-docs`.

## Confirmation

- **Measured.** Over the 45 most recent merged pull requests, 27 pairs were open at the same time
  and both changed the baseline. Merged three ways as written, 23 of those pairs conflict. Without
  skipped-only rows, 13 do. Every single-hunk conflict disappears. The ones left are new entities
  at a scorecard's top level, added side by side
  ([research log](../research-log/2026-12-06-skipped-entities-out-of-the-ratchet-baseline.md)).
- **Kept.** A skipped row that says more (a waiver) is still stored. An entity that was scored and
  becomes skipped is still reported as a change, not an improvement (D67).
- **Changed.** An entity that stops being skipped was not in the baseline, so it is new: the
  scorecard's new-entity floor (`ratchet.newEntitiesAtLeast`) applies. Before, it was reported as
  a change. Lifting an exemption is a policy change, and `--update --accept <scorecard>` is the
  path for one that falls short.
- **Not done.** Leaving out clean entities in every scorecard would remove the conflicts that
  remain. It would also stop reporting "now fails" for a clean entity in a scorecard whose floor
  is below its top level, because a missing entity is held only to the floor. Compact scorecards
  (D01M7ZRAJT47W11X5X3FEJ6QTX8) already do this where the floor is the top level.
