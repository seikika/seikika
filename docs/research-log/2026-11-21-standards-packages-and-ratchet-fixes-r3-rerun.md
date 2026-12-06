---
date: 2026-11-21
commit: 7d33227301
---

# Standards packages and ratchet fixes (R3 rerun, D01M7Z2ZZ97VZQNTDT4QQHM3HQD)

Checked by hand on the A/B's fork copies against the same ground truth (`experiments/standards-ab/harness`). `packages/file-size` on Codex (`codex-rs/**/*.rs`, tests excluded, limit 800): 191 of 191 files with exact line counts, in 1.9 s; all four scripted gate cases right; limit 700 with `--update --accept module-size`: 229 of 229, the campaign restarted. `packages/pattern-count` on PostHog at `153f1b8d` (S1's pattern and exemptions): 28 of 28 files and 80 of 80 matches, in 3.2 s. The A/B's Seikika arm took about 36 s per run, almost all of it one `git log` per file for `lastChange`; that is now one history walk, and packages turn it off. `packages/semgrep` with semgrep 1.163.0 (PostHog's CI pin) and `.semgrep/rules/no-direct-persons-db-orm.yaml`: 104 findings in 33 files, all suppressed and none active, matching PostHog's green semgrep job; 3 min 23 s, which is semgrep's own run time. semgrep's JSON has no flag for suppressed findings with `--disable-nosem`: without it the same directory gave 0 results, with it 19, so the parser marks a finding suppressed by the `nosemgrep` comment on its line or the line above. The S4S ratchet caught this change's own longer functions (`ratchet`, `Pipeline::score`) and a huge `main`; they were split before committing
