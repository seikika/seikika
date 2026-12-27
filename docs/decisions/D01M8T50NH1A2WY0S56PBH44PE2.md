---
id: D01M8T50NH1A2WY0S56PBH44PE2
decided: 2026-12-02T01:13:29Z
---

# JavaScript line coverage is scored from Node's test runner

## Decision Outcome

**JavaScript and TypeScript files loaded by the node:test suites that CI runs without the seikika binary are scored for line coverage using Node's built-in coverage.** Those suites are `npm/report-ui/scripts/review-map.test.mjs` and `scripts/check-coupling.test.mjs`. Seikika for Seikika gains a `JsCoverage` kind and `maintainer-js-coverage`. Bronze means Node reported a line percent. Silver means every counted line ran. The campaign `raise-js-line-coverage` asks every measured file to reach silver. `scripts/retrospectives/pilot.test.mts` and `scripts/github-emulate` also use `node --test` in CI, and they need a built seikika binary, so they are not in this portal job.

Rust, Python and shell are not on this scorecard. CI runs `cargo test` without `llvm-tools` or `cargo llvm-cov`, Python without `coverage.py`, and shell with `bats`, shellcheck and shfmt. None of those commands reports line coverage.

## More Information

**Status:** ✅

**Where:** [design/seikika-for-seikika.md](../design/seikika-for-seikika.md), [design/thresholds.md](../design/thresholds.md)
