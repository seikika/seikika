---
date: 2026-11-20
pr: 3
commit: efbeb2e838
---

# Portal report on the docs site

**Context:** D92

`site/public/report/index.html` is `seikika report portal --skip runner,github-actions -o html` (286913 bytes). A second run matches byte for byte. The Starlight page `site/src/content/docs/demo/report.md` links to `/seikika/report/`, which resolves because the file is under `site/public`, and the page is `maintainer-site` gold. CI `cmp`s the committed file with a fresh run. The test runner and the GitHub API stay skipped, as in the fast ratchet
