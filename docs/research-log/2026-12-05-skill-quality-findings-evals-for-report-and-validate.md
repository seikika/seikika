---
date: 2026-12-05
pr: 378
commit: 890cd1b9b6
---

# Skill-quality findings: evals for report and validate

The first `skill-quality` reviews left three findings open: `report` and `validate` had no evals, and
`assess-calibrate`'s description routed adding calibration to a body that never said how. Fresh
agents re-reviewed each change under the calibrated assessor id (`claude-code#skill-quality-reviewer`),
seeing only the brief, the skill and its siblings, not the earlier verdicts or the calibration cases.

| Check | Result |
|---|---|
| First re-review of the three skills | `report` passed every criterion. `validate` still failed `evals-discriminate`: an agent without the skill passes its evals, because `seikika test` already refuses to run while validation fails and `--help` gives the exit codes. `assess-calibrate` failed `routes-precisely`: "after a rubric's criteria are revised" overlapped `assess-impact`, and "can be trusted" overlapped `assess-check` |
| Changes after it | `validate` forbids deleting the rule, include or fixture an error names just to reach exit 0, with an eval for it. `assess-calibrate` hands rubric-edit impact and freshness to those two skills by name |
| Second re-review, by another fresh agent | Both pass every criterion. It broke a scratch copy of the reference portal to confirm `validate`'s exit codes (1 for a bad CEL field or fixture line, 2 for a missing include or invalid YAML), and ran a two-case calibration of its own to confirm `assess-calibrate`'s steps |
| `seikika assess check .seikika` | Exit 0; skill-quality 4 fresh, 0 stale |
| `seikika assess findings .seikika --changed-since origin/main` | All three findings closed as passed by a fresh assessment |
| `agentskills validate` on the three skills | Valid |

The reviewer noted one inaccuracy it did not fail: `validate`'s step 2 says most errors suggest a
fix, but the errors it produced named the problem without one. Both reviewers ran with more
connectors skipped (`surfaces`, `module-coupling`, `js-coverage`, `maintainer-openssf`,
`maintainer-shell`) because the worktree had no `node_modules` or Scorecard; none of them reports
facts about skills, and `assess check` confirms the subject hashes.
