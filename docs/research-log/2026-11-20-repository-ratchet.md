---
date: 2026-11-20
pr: 11
commit: c51efae79a
---

# Repository ratchet

**Context:** the three cards that held `maintainer-repo` at none

`actions/setup-python` pinned to `a26af69` (the `v5` tag, package 5.0.0). Every `actions/checkout` in `ci.yml` sets `persist-credentials: false`. zizmor 1.32.0 on `.github/workflows` and `actions`: `codeql.yml`, `release.yml`, `image.yml`, `pages.yml` and `scale-slo.yml` clean; `ci.yml` left with low `self-repository` (three `./actions/report` uses; actionlint 1.7.12 rejects `$/…`) and `adhoc-packages`, plus informational template injection; `actions/report/action.yml` one informational template injection. `release.yml` was not edited (D98). `.github/zizmor.yml` ignores `excessive-permissions`, `template-injection` and `unpinned-images` on that file only: workflow-level `contents: write`, `github.ref_name` in the plan step, and a container expression that is null for these targets. Supply chain, which D85 left empty on purpose: `.github/dependabot.yml` (cargo at `/`, `experiments/build-cost`, `experiments/derived-state-scale`; npm at `ui`, `site`, `experiments/typescript-builder`; github-actions), `.github/workflows/codeql.yml` (`github/codeql-action` init and analyze at `1bd86f2`, v4.39.4, `build-mode: none`, languages rust, javascript-typescript, python), `SECURITY.md`, and `.github/CODEOWNERS` (`.github/` owned by `@loganvolkers`). actionlint 1.7.12 clean on `ci.yml` and `codeql.yml`

**Notes:** Code scanning has not been observed on GitHub. `build-mode: none` can miss alerts that a build would see. Dependabot has not opened a pull request yet
