---
id: D01M8T5JVWYE01JCDHEEK56YB71
decided: 2026-12-02
---

# A testing contract's review is versioned by its own sources, not the CI workflow

## Decision Outcome

**A `testing-contract` entry's hash covers its specification, implementation, tests and fixtures, but no longer the `ci` workflow file.** Every contract named the same `.github/workflows/ci.yml`, so any edit to that file made all of their reviews stale at once. On 2026-12-01 one unrelated CI edit, 25 minutes after the 0.5.0 assessments were refreshed, staled all eleven and blocked the release (whose check requires fresh assessments) until each was reassessed. Whether CI still runs a contract's tests stays checked mechanically: `notInCi` lists declared tests that no workflow executes, and `ci-discovers-tests` fails on it. A CI change that weakens how a test runs, without removing it, no longer prompts a review by itself; `reliable-execution` verdicts are re-examined when a contract's own sources change.

## More Information

**Status:** ✅

**Where:** [.seikika/seikika.yaml](../../.seikika/seikika.yaml) (`testing-contract` source) · [design/correctness-testing.md](../design/correctness-testing.md)
