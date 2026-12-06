---
date: 2026-11-21
pr: 24
commit: ced24f1f29
---

# Missing data, waivers, and the report gate

**Context:** D01M7Y5VWKW5TDS0VQWZFPRQ27N, D01M7Y5VWNAWB8K1DNMY31KQPQ0

`tests-pass` and `clippy-clean` are `dataFrom: runner`. Run-history rules are `dataFrom: github-actions` and no longer use `has(entity.runs)`, so a skipped connector is `unknown` ("no data from connector …") rather than a failure. An all-unknown level is not granted. `--ci` refuses an unknown only when its `dataFrom` connector was not skipped; `ci-lint` is not skipped, so a missing zizmor still fails. Overview leads with `repoRollup`. `.github/zizmor.yml` is deleted. `no-high-findings`, `no-medium-findings` and `zizmor-clean` on `workflow:.github/workflows/release.yml` are waived and keep their evidence. CI no longer `cmp`s `site/public/report/`. `assess check` exits 1 on a stale recorded assessment. Pin fix text includes `git ls-remote`

**Notes:** The live levels are whatever `seikika report portal --skip runner,github-actions` records in this change. Code scanning has still not been observed on GitHub
