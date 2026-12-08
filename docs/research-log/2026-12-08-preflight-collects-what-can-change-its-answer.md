---
date: 2026-12-08
---

# Preflight collects what can change its answer

**Status: measurement in progress.** This entry records the evaluation behind
[D01M9BVQAFQE5Y28QEK0QM8VC4M](../decisions/D01M9BVQAFQE5Y28QEK0QM8VC4M.md) and friction report
[#573](https://github.com/seikika/seikika/issues/573).

## Question

Is `seikika skills preflight PATH --portal .seikika` worth calling before an edit? That depends on
three things: it must answer, it must answer quickly, and the answer must name standards that an
agent would otherwise miss.

## Method

- **Sample.** 30 files drawn with seed 573, two per top-level area, from the files changed by the
  last 14 merged pull requests (#512 to #571) that still exist. Two more were hand-picked because a
  session skipped preflight on them: `npm/report-ui/src/lib/standing.ts` and
  `crates/seikika-cli/src/install.rs`.
- **Arms.** The pre-fix binary built from `main` at f9a4d6f (full collection), then the fixed binary
  (two rounds), one call per file, run sequentially from the checkout root. Both used the same
  connector binaries, ruff 0.14.0, PyYAML, and the CI report action's skip policy
  (`runner,github-actions`).
- **Equivalence.** The two JSON answers are compared with `snapshot`, `coverage` and
  `collectedConnectors` removed.
- **Machine.** Debug build in a cloud container.
