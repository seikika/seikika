---
date: 2026-12-06
---

# Skipped entities out of the ratchet baseline


**Leaving skipped-only entities out of `.seikika/results.json` takes the baseline conflicts
between pull requests open at the same time from 23 pairs to 13, out of 27 pairs where both
changed the baseline.** Every single-hunk conflict goes. See D01M94WTBR0D754M0GZ3H6W3AVV.

**Sample.** The 45 most recent merged pull requests, up to #397, fetched as
`refs/pull/N/head`. For each one, its original work is the last first-parent commit before it
first merged main. A pair counts if the two were open at the same time (each was created before
the other merged) and both changed the baseline from their merge base.

**Method.** `git merge-file` merged the two versions of the baseline against their merge base,
twice:
- as written;
- with every `{"level": "skipped"}` row removed from all three files first.

| | Pairs |
|---|---|
| Open together, both changed the baseline | 27 |
| Conflicting as written | 23 |
| Conflicting without skipped-only rows | 13 |

**What each pair hit.**
- The 10 pairs that stop conflicting each had a single hunk. That hunk was neighbouring
  `doc:docs/research-log/…` entries, which `maintainer-docs` skips. This session's four pull
  requests (#392, #393, #395, #397) made 6 of these pairs, and each one cost a merge of main,
  an `--update` and a full CI run.
- The conflicts that remain are mostly new entities at a scorecard's top level, added side by
  side: for example, two new connectors in `maintainer-connector`, or two new site pages. A
  few long-lived pull requests, such as #303 against #377 and #378, conflict in dozens of places
  either way.

**This repository's baseline** held 637 skipped-only rows, 506 of them in `maintainer-docs`.
The new binary passed `--ci` against the old file, which was not stale. `--update` then
reported "dropped its skipped-only entities", and the file went from 16,355 to 14,444 lines. A
JSON comparison confirmed that the old file with its skipped-only rows removed equals the new
one.

**Checks.** `cargo nextest run --workspace` ran 947 tests and all passed. They include:
- the unit test `the_baseline_stores_no_skipped_only_entities`;
- `skipped_entities_stay_out_of_the_baseline` in `crates/seikika-cli/tests/ratchet.rs`. It
  checks that a new out-of-scope entity leaves `--ci` passing, that a baseline written the old
  way is not stale, and that `--update` drops its row.
