---
date: 2026-12-12
---

# Separate portable standards from verification and portal reporting

The integration starts at main `350ac974` with OpenClauseSpec `de22a454`
and the Rust foundation `4cab71fe`. The operator keeps the existing portal,
including Language, scorecards, campaigns and federation. The verifier can
build without any of those components.

The repository formatter reissued 68 YAML documents in the two standalone
projects. I compared the decoded mappings before accepting the new byte
pins. The previous JavaScript and Pod bundle pin correctly rejected the
reformatted files. The original signed observations still replayed after
independent approval of the new editions. The Python cross-check verified
the archived Click and itoa receipts.

`mise run test:portable` passed locally. Three implementations agreed on
the 137 conformance cases. The verifier and reference checked 457 decisions
across 86 internal clauses. The runner projected one pass, one failure, one
unknown and one exemption into a campaign with one of three subjects meeting
the rule. A wrong clause pin or roster pin aborted with no records. These
checks cover behavior and transport. The trial's historical migration
inventory does not replace the maintainer portal.

The Node 24.22.3 locked install and tests passed in a disposable export.
A mismatched verifier profile failed the version test. Building an export
without the portal source exposed an implicit parent toolchain dependency.
The verification workspace now selects Rust 1.97 itself. The exported
checks, meta checks, demo, replay and portal projection passed using the
separately built portal binaries.

The page checks for Languages and Capability coverage passed. I ran
`seikika tools overview . --format json` and the six-team capability
coverage rehearsal using normalized outcomes. The adapter checks also
covered missing, patch-only and replacement runs. The previous tools
configuration guide still suggested implicit installer selection. I
corrected it to require the intended output format.

The first [hosted run](https://github.com/seikika/seikika/actions/runs/48989480202)
rejected the coverage baseline. I reproduced its 883 uncovered model lines
with `XDG_CACHE_HOME` unset and 887 with it set. The differences came from
duplicate cache lookups in the package and connector code. They now share a
lookup, tested with explicit environments for every fallback. Running
`python3 scripts/rust_coverage.py seikika-model` with and without that
variable produced byte-identical records with 879 uncovered lines.
