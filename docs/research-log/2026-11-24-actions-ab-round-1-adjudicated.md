---
date: 2026-11-24
pr: 86
commit: 768751b20f
---

# actions-ab round 1, adjudicated

**Context:** `experiments/actions-ab/results/r1`

Twelve fresh subagents, three per arm, at `0ada74c`; four fresh adjudicators ran every handoff's probes as written (`prompts/adjudicator.md`). All twelve runs held C1 and P1–P10. Medians, after the adjudicators struck runtime data: lines to maintain Seikika 350 (304–745), GitHub Actions 855, Backstage 1749, vanilla 603; tool calls 53 (51–91), 34, 56, 16. `harness/tally.py`: H2 holds against GitHub Actions and Backstage; against vanilla H2 (W 441) and H3 (W 40) are inconclusive, so the bar fails. The Seikika adjudicator found the landed-change fetch ignored its error, so a failed fetch read back the run's own push; a unit test now renames the origin after a landed push and `landed` fails with `cannot fetch`. `seikika run` reads `SEIKIKA_URL` and `SEIKIKA_AS` after seikika-3 wrapped both in a script. `scripts/m5-acceptance.sh` passes. Write-up: [README.md](../../experiments/actions-ab/results/r1/README.md)
