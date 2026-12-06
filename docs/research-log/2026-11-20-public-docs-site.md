---
date: 2026-11-20
pr: 3
commit: efbeb2e838
---

# Public docs site

**Context:** D91

A Starlight site in `site/` (`base` `/seikika`, project Pages). `astro build` (Astro 7.4, Starlight 0.43) emits 7 pages. Root-relative markdown links are not rewritten with `base`, so each one includes `/seikika`; the built HTML has no link that starts at the domain root. `workspace` emits one `site-page` record per content page (title, description length, draft, sidebar reach from `astro.config`, resolving links including root-relative slugs, secret shapes). `maintainer-site`: all 7 pages gold. `package-json:site/package.json` gold (`npm ci` in `.github/workflows/pages.yml`). That workflow is `maintainer-ci-security` gold and `maintainer-ci-reliability` none (no run history). `actions/checkout` and `actions/setup-node` are pinned to commits in `ci.yml` as well, so `pinned-everywhere` passes. Fixtures: focused gold, draft bronze, unsafe none. New rules, the scorecard, the kind and its fields are meta gold. `maintainer-docs`: 63 silver, 8 skipped. `seikika test portal` 92/92. Workspace conformance 25/25 (site-page resync: 7, package-json resync: 3, doc resync: 71). Reference portal `expected/` was not regenerated. Ratchet `--update` then `--ci` matches; no regressions. zizmor 1.32.0 reports no findings on `pages.yml` (3 suppressed). Not run: a browser pass of the published Pages URL, which is not live until the repository's Pages source is GitHub Actions
