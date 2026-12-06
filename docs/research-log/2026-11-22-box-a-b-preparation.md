---
date: 2026-11-22
commit: 4dc90d4021
---

# Box A/B preparation

**Context:** `experiments/box-ab`

On the PostHog fork at `153f1b8d`. **semgrep 1.163.0 stalls on a closed network:** the startup version check waits about 190 s per run. It took 315 s for PostHog's 26 local rules where 129 s was the work, and one run sat 9 minutes despite `SEMGREP_ENABLE_VERSION_CHECK=0`. `--disable-version-check` removes it, but semgrep refuses the flag twice and prints its usage. The semgrep kit now passes it. **Truth at the pins:** two light local rules give 209 findings in 63 files, all suppressed (17 s); ruff 0.14.11 finds 0 and 0.15.0 finds 28 UP042 in 19 files; actionlint 1.7.12 finds 3 (no shellcheck); zizmor 1.32.0 offline over `.github/` finds 335 in 87 files; hogli's WF001 finds 0, run through a shim for its two imports. `check-idor-model-coverage.py` needs Django and PostHog's backend, so it was dropped from the plan. **Planted changes:** the dry run caught three that moved the wrong tool: a semgrep probe in a file the rule excludes, a template expression that also tripped actionlint, and a reusable-workflow call that zizmor's `self-repository` flags. All were fixed, and each of the nine now moves exactly its tool. The harness first read semgrep's usage message as zero findings; it now fails on any tool error.
