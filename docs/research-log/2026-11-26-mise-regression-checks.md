---
date: 2026-11-26
pr: 131
commit: 3a13ccc607
---

# Mise regression checks

A clean Linux install loaded all 14 maintainer tools and passed Rust formatting, the frozen pnpm install, and the dist plan check for all five release targets. A GitHub API fixture served locally built v0.2.0 Linux archives and metadata for the other targets. The operator check installed both binaries, found the workspace connector, reproduced its report baseline, and locked all ten platform assets. A selector that matched the wrong archive and a missing Windows workspace archive both failed the corresponding checks.
