---
date: 2026-11-23
commit: 8c1c30be58
---

# deploy-ab, first run

L2 (`probes.py`) and L4 (`--suite l4`) passed on the Acme seed with no `--fixtures` before either agent. Arms were sequential, Seikika then Backstage, model `inherit`. Seikika at `http://127.0.0.1:8080` passed S1–S3 and T1–T4 (38 tool calls, 178 s). Backstage at `http://127.0.0.1:7007`, created with `@backstage/create-app@0.9.4`, passed S1 and S3 and failed S2: the entity page is the guest shell and does not contain `payments-api` or `group:payments` (138 tool calls, 1063 s). Neither transcript nor Task result contained a token count. OpenFGA mirror commit `846caa914481d402496ef392fd238870d27fc10d`. create-app rejected Node 22.23.5; that arm used Node 24.22.3. Hypothesis deploy-usable does not hold. Details in [experiments/deploy-ab/RESULTS.md](../../experiments/deploy-ab/RESULTS.md). Adjudicated as inconclusive (D01M83RDWR52WVNER0MV5T84NSX)
