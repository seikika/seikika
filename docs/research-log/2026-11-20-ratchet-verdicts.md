---
date: 2026-11-20
commit: ef5b421066
---

# Ratchet verdicts

**Context:** D96

`crates/seikika-cli/tests/ratchet.rs` drives `seikika report --fixtures --baseline --verdict` through every verdict: `missing-baseline` (exit 1 under `--ci`), `--update` creating the file, `pass`, `regressed` (evidence grew 1 → 2 and a rule started failing, listed as data), `--update` refusing to write a regression, a new entity below the floor, `stale` (exit 0 alone, 1 under `--ci`), and a portal that doesn't load (`error`, exit 2, verdict still written). `actions/report/run.sh`, run locally on a pilot made from the starter, gives `regressed`, exit 1 and one `::error` annotation after adding an individual to CODEOWNERS. The failing path in the composite action (its last step) is exercised only in CI's `report-action` job. zizmor 1.32.0 suggests `uses: $/…` (GitHub's self-repository syntax, from GitHub's changelog of 2026-07-30 as cited in zizmor's docs; secondary) over `uses: ./…`, but actionlint 1.7.12 rejects `$/…` as a missing ref. So CI keeps `./…` and doesn't add a fourth use: the action's passing `ci` path is the Seikika-for-Seikika step
