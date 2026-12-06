---
date: 2026-12-05
---

# Checklist triage: cheaper assessors with checks on `skill-quality`

- Ran the first slice of [design/inspection-programs.md](../design/inspection-programs.md) §6.1 as
  [experiments/checklist-triage](../../experiments/checklist-triage/README.md). It used 31 calibration
  cases, six arms (three model tiers, two efforts of the frontier tier, with and without checks), two
  runs each, in fresh subagent sessions limited to reading the brief and writing answers. The bars and
  decision rule were committed in a1b0ac6 before any answer was read.
- Outcome: pre-registered rule 2, "checks add nothing". Every verdict arm qualified (AC1 ≥ 0.98, fail
  recall ≥ 0.971), the small tier included. With checks, the small tier failed L1 (escalation recall
  0.941): a check accepted naming a command as specificity, which the criterion doesn't. Frontier
  answers were identical at low and high effort.
- Tokens couldn't separate the arms. Sessions processed 182k–284k tokens each, mostly cache
  reads of a base context of about 70k; the brief is about 6k–7k of it (estimated from its size).
  Usage is summed from the transcripts (first reported as the final context, 76k–88k; corrected).
- Limitations: self-authored cases and labels, short-fact briefs rather than repository reads, one
  vendor family, a ceiling on every verdict measure. Not reproduced elsewhere.
- Code verified: `cargo fmt --check` and `cargo clippy --all-targets -D warnings` pass for the
  changed crates. `cargo test --workspace --no-fail-fast` passes except
  `confine::tests::a_confined_connector_cannot_read_a_sibling` in `seikika-api`, which this change
  doesn't touch; the session runs as root, which file confinement can't restrict. A first run also
  failed `actions::storage::tests::a_released_lease_is_free_while_children_are_spawned` once, and it
  passed on rerun.
