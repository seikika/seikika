---
date: 2026-11-24
pr: 91
commit: 08f071aab8
---

# Pinned tools for the design-review stage

An independent assessment of `maintainer/design-review` failed `reuses-artifacts` twice: first because capture installed unpinned Playwright and axe-core, then because `report-ui/scripts/fixtures.sh` needed scorecard and staticcheck installed by hand (`seikika tools install portal --dry-run` printed `SKIP scorecard 5.7.0`; staticcheck's only declared route compiles it with Go). Capture now runs on `report-ui`'s lockfile (`NODE_PATH=report-ui/node_modules`); `scripts/ci-tools.sh` installs staticcheck 2026.2.2 from its release tarball (SHA-256 `14c081e0…`, `staticcheck -version` prints `2026.2.2 (0.8.2)`), and `fixtures.sh` installs actionlint, scorecard and staticcheck from there and zizmor and ruff with `seikika tools install portal` before `seikika doctor`. The same assessment measured `check` 0.2 s, `build-storybook` 1.6 s and the probe 33.9 s (212 of 212).
