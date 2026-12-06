---
date: 2026-11-20
commit: db74444411
---

# GitHub Actions tools and standards

**Context:** D70

zizmor 1.32.0 (pip) and actionlint 1.7.12 (`go install`) run on this repo: zizmor 30 findings (27 in `ci.yml`: 13 high `unpinned-uses`, 6 medium `artipacked`, 4 low, 4 informational; 3 in `actions/report/action.yml`), identical through the runner connector; actionlint 0 errors on `ci.yml`, and passing `action.yml` directly gives false errors (it lints workflows only). GitHub workflow dependency lockfiles (`.github/workflows/actions.lock`, `gh actions-lock`) found in `github/docs` (feature flag fpt/ghec, not GHES; zizmor support experimental). `seikika test portal` 31/31; ratchet `--ci` matches with both tools, and without them reports 7 unknown rules and refuses `--ci`/`--update`. Not verified: the `github-actions` connector against the real API (no direct API access here; statistics checked on run data read through GitHub's MCP tools and against the mock). A first install attempt (actionlint into a temporary GOPATH, combined with other commands) was blocked by the session's permission classifier; a plain pinned `go install` then worked
