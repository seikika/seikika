---
date: 2026-11-21
commit: f5b00262f5
---

# Box and tools: take-it-out and slots

**Context:** `docs/design/seikika-and-tools.md`

Three checks for the box's promises. (1) actionlint 1.7.12 reads `.github/actionlint.yaml` with `self-hosted-runner.labels` and `paths.<glob>.ignore`: a workflow with a custom runner label exits 0 with the config and fails without it, so the `github-actions` package's `-ignore` flags can move into the tool's own file. (2) `zizmor 1.32.0 --offline --format sarif` emits SARIF 2.1.0 (7 results on this repo's `ci.yml`). (3) semgrep 1.163.0 `--sarif`, without `--disable-nosem`, reports `nosemgrep` findings with `suppressions: [{kind: inSource}]` (22 results on PostHog's `posthog/management/commands`, against 19 in the JSON run with `--disable-nosem`; the difference is not yet explained). So a standard SARIF slot gets suppressions without the comment heuristic in `parse: semgrep`
