---
date: 2026-11-23
commit: 80f8b2f2bf
---

# deploy-ab, rerun

Same probes. The portal image pushes the directory. Seikika at `http://127.0.0.1:8080` passed S1–S3 and T1–T4 (46 tool calls, 136 s, glue 0). Backstage at `http://127.0.0.1:7007` passed S1 (13 entities) and S3 and failed S2: the page title is `Scaffolded Backstage App` and the HTML does not contain `payments-api` or `group:payments` (82 tool calls, 626 s, 207-line catalog module). The catalog API has the entity. No token counts. Defeat: changing Seikika cannot make Backstage pass S2 or make the runtime return tokens. Details in [experiments/deploy-ab/RESULTS-v2.md](../../experiments/deploy-ab/RESULTS-v2.md). Verdict superseded: inconclusive, not a defeat (D01M83RDWR52WVNER0MV5T84NSX)
