---
date: 2026-11-21
commit: 567ed124b6
---

# Finding tools

**Context:** D01M801A9QNVCSBBJATYV721TCS

`seikika tools find` on this repository, and read-only on the PostHog, Codex and gh-aw forks. 7, 13, 7 and 8 tools found; 10, 15, 13 and 16 scripts. Release build: 0.12 s on PostHog, 1.06 s on gh-aw (25 MB of workflow YAML; debug build 12.7 s). Noise in the first runs: comments, Python scripts' code, and gh-aw's Markdown workflows. All three were cut, and the outputs compared identical before and after the `RegexSet` rewrite. golangci-lint 2.5.0's SARIF checked by hand: it needs `--show-stats=false`, or a summary follows the JSON on stdout, and `--issues-exit-code=0` to exit 0. The catalog's ruff command on PostHog's `posthog/api` gave valid SARIF 2.1.0 with 0 results, and left the fork unchanged. **Not checked:** eslint, hadolint, gitleaks, trivy, tflint and biome's SARIF commands. Their catalog entries say so.
