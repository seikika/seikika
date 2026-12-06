---
date: 2026-12-02
pr: 305
commit: c345e95a36
---

# Rubric fixture examples

`meta-rubric`'s `discriminates` now reads a passing and a failing example per criterion from the
rubric (D01M8T3DM5SCP2P655X354E65MY). Adding `examples:` to all 39 criteria of the 10 rubrics in
`.seikika` and the first-party packages left every rubric hash unchanged: `seikika assess check`
reported no assessment made stale by the examples. The manifest schema accepted a criterion with a
pass and a fail example and rejected a blank `case`, a missing `case`, `verdict: unsure` and an
unknown key. The YAML example on the public assessments page validated. `pnpm verify:package`
passed every stage for `meta-scoring` and `release-retrospective`. The browser stage needed
`PLAYWRIGHT_CHROMIUM_EXECUTABLE` here because the pinned Playwright expected a different Chromium
build than this container provides.
