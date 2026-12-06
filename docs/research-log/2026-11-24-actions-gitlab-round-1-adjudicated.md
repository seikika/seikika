---
date: 2026-11-24
pr: 88
commit: 36c22e91d5
---

# actions-gitlab round 1, adjudicated

**Context:** `experiments/actions-gitlab/results/r1`

Six fresh subagents, three per arm (Seikika vs GitLab CE 19.6.1 with its runner), at `8c8ea2c` on `set-codeowners` across three imported projects and an org project in a GitLab-only group, prompts committed before launch. Each run got exactly its committed prompt and touched no other group or workspace (`<run>.prompt.json`, `<run>.isolation.json`). Two fresh adjudicators, each with runs from both arms, ran C1 and P1–P11 from each handoff against the live GitLab: all six fully pass, with no fixes, no strikes and no Premium credit. Medians: lines Seikika 247 (154–271) vs GitLab 1,076 (900–1,542), *W* 642; calls 38 (35–54) vs 78 (76–82), *W* 19; GitLab settings changed 1–3 vs 14–19. `harness/tally.py`: H1, H2 and H3 hold, so the bar passes. Labelled: Seikika's `forges[].identity` was built from this task's dry run. A Seikika run found that a loopback `seikika serve` trusted the header on an `identity: true` portal; fixed after the round (`52982d1`). Write-up: [README.md](../../experiments/actions-gitlab/results/r1/README.md)
