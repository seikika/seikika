---
date: 2026-12-05
pr: 377
commit: 640b21be9a
---

# Assessment trust, step 4: findings

Findings (D01M92BWVJ8GY2QDM4CWQ0H5RMR, [assessment-trust.md](../design/assessment-trust.md) §5) were
run against this repository's own assessments and the package's test portal.

| Check | Result |
|---|---|
| `seikika assess findings .seikika --skip runner,github-actions` | 222 open findings in this repository's assessments: 91 `open`, 131 `stale` (their subjects changed since), none `due` or `orphaned`; every one resolves an owner |
| The same with `--changed-since origin/main` | Exit 0, nothing closed: adopting revisions in step 3 kept every finding's id |
| `crates/seikika-cli/tests/assess.rs` `a_finding_closes_only_by_a_fresh_pass` | In a git repository: a verdict flipped under the same `at` closes as `edited` and exits 1; a deleted assessment as `deleted`; a later passing assessment as `passed`; the brief writes `since` for the open finding |
| A waiver on `meta-finding` in a copy of `packages/meta-scoring/tests` | With `expires: 2099-01-01` the rule reads `waived`; with `2026-01-01` it fails again, so a finding is never accepted for good |
| `seikika test` on `.seikika` and `packages/meta-scoring/tests` | 218 and 9 passed |
| `seikika skills check '.seikika/writing-skill.json' 'site-page:npm/site/src/content/docs/operators/assessments.md'` | All six structural rules pass after the "Close a finding" section |
| The ratchet | Caught two gaps before the commit: the `assess-findings` skill's description had no trigger word, and no fixture finding carried `part`; both fixed, no regressions |
