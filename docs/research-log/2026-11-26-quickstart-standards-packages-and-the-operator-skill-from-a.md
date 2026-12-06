---
date: 2026-11-26
pr: 147
commit: 86452eb3a0
---

# Quickstart, standards packages and the operator skill from a fresh directory

`seikika init` was run in a fresh directory with the quickstart defaults. Workspace scored the
Markdown link, the ratchet caught the renamed target, and restoring it matched the baseline. The
new portal reached `/readyz` when served locally. A portal with all six connectors and all nine
standards packages passed `install`, `install --frozen`, and `validate` with a local package cache.
The GitHub Actions, pnpm and Expo, and Storybook packages also installed from their pinned commit
through a local Git mirror. The operator skill passed `skills-ref validate`.

|---|---|
