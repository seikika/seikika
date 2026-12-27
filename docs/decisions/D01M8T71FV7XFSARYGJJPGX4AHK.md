---
id: D01M8T71FV7XFSARYGJJPGX4AHK
decided: 2026-12-02T01:48:53Z
---

# JavaScript coverage is a score on each npm package

## Decision Outcome

**Line coverage from Node's test runner is stored on `PackageJson`, and `maintainer-js-coverage` scores each package.** There is no `JsCoverage` kind. Bronze means Node reported a line percent for that package. Silver means every counted line in the package ran. `raise-js-line-coverage` is the aggregate: how many measured packages are at silver, and the sum of their uncovered lines.

This replaces the kind introduced in [D01M8T50NH1A2WY0S56PBH44PE2](D01M8T50NH1A2WY0S56PBH44PE2.md). The tool is unchanged: `node --test --experimental-test-coverage` for the suites in `scripts/js-coverage.mjs` that do not need the seikika binary. A file's lines count toward the nearest `package.json`. Rust, Python and shell stay off the card. CI runs no coverage tool for them.

## More Information

**Status:** ✅

**Where:** [design/seikika-for-seikika.md](../design/seikika-for-seikika.md), [design/thresholds.md](../design/thresholds.md)
