---
date: 2026-11-24
pr: 86
commit: 768751b20f
---

# actions-ab round 8, held-out task, adjudicated

**Context:** `experiments/actions-ab/results/r8`

Twelve fresh subagents, three per arm, at `8519cd5` on `add-notice`, which no Seikika doc covers, with an org-level release group (R9). Each run got exactly its committed prompt and read no other workspace (`<run>.prompt.json`, `<run>.isolation.json`). Four fresh adjudicators ran C1 and P1–P11 from each handoff: all twelve fully pass, with no fixes. Medians after strikes: lines Seikika 241 (186–242), GitHub Actions 1330, Backstage 1882, vanilla 952; calls 36 (23–42), 52, 81, 20. `harness/tally.py`: H2 holds against every rival, H3 holds against Backstage and is inconclusive against the other two, so the bar passes. An independent fit audit ([FIT-AUDIT-r8.md](../../experiments/actions-ab/results/FIT-AUDIT-r8.md)) found P4 and P5 hold with corrections: R9 was anticipated, so Seikika's P9 and calls are labelled. Its corrections are made (`38e9549`, D01M87579Y5AZWR1Z29S802VP2K). Write-up: [README.md](../../experiments/actions-ab/results/r8/README.md)
