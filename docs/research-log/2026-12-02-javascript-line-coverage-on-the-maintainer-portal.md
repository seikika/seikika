---
date: 2026-12-02
pr: 306
commit: 52a1131d90
---

# JavaScript line coverage on the maintainer portal

On Linux with Node v22.23.4, `node --test --experimental-test-coverage` is the coverage tool CI's `node --test` steps already have. Rust 1.97.0 has clippy and rustfmt only: no `llvm-tools`, `cargo llvm-cov`, grcov or tarpaulin. Python 3.12 has no `coverage` module. Shell CI runs bats, shellcheck and shfmt, not kcov or bashcov.

Before a test of the review-map CLI, `npm/report-ui/scripts/review-map.mjs` was at 85.00% lines (uncovered 35-40), 90.00% branches and 50.00% functions. The new test `a missing Storybook index is reported without a stack trace` failed on an uncaught `ENOENT`. After reporting that missing file, the same command reported 100.00% lines and 100.00% functions. `scripts/check-coupling.mjs`, run with the workspace dependencies installed, was at 97% lines with 9 uncovered lines (`59-60`, `120-121`, `128`, `209-210`, `251-252`). A partial run of `scripts/retrospectives/pilot.test.mts` (the cohort test only; the second test needs the seikika binary) covered `scripts/retrospectives/github.mts` at 40.77% lines. That suite is not in `maintainer-js-coverage`.

`seikika campaign --portal .seikika --baseline .seikika/results.json raise-js-line-coverage --skip runner,github-actions` printed `1 of 2 meet it` and a measure of 9 uncovered lines. [Decision](../decisions/D01M8T50NH1A2WY0S56PBH44PE2.md)
