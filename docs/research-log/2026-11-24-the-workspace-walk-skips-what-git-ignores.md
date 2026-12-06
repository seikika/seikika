---
date: 2026-11-24
pr: 91
commit: 08f071aab8
---

# The workspace walk skips what git ignores

**Context:** `seikika-connect::files::walk`

With the OpenFGA clone in the git-ignored `examples/openfga-portal/checkout/`, a local `seikika report portal` scored OpenFGA's `.github/instructions/*.md` and `CLAUDE.md` as Seikika's agent docs and the repository level fell to none, while CI's fresh clone stayed at bronze. The walk now lists `git ls-files --cached --others --exclude-standard` and falls back to the disk outside a work tree; regenerated, the S4S fixture lost the four clone agent docs and five clone examples, and the repository level read bronze as in CI. Unit test `walk_skips_what_git_ignores` covers both paths
