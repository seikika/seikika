---
date: 2026-11-23
commit: a4e5338e56
---

# DX Benchmark record correction

**Context:** D01M83RDWR52WVNER0MV5T84NSX, D01M83RDWQ5EVKY5SFHDWAD5HFH

An agent that designed neither benchmark adjudicated connector-ab and deploy-ab from their records. **deploy-ab prompts:** recovered from the first user message of all five launches. The two Seikika launches are byte-identical, and so are the three Backstage launches. They are committed in `experiments/deploy-ab/prompts/` with sha256 sums. **deploy-ab facts:** both Seikika agents' final messages say the `seikika-acme:local` image and the `acme-portal-1` container "were already correct" and only needed restarting, though the prompt says the portal is not running and the database is empty. `probes.py` S2 sends only Seikika `x-seikika-user` and `?as=`. The rerun's unscored Backstage launch `bc-49ebdbc7` made 80 tool calls that overlapped the scored launch `bc-c748ae14` by about 10 minutes. **connector-ab facts:** `git log -- experiments/connector-ab/prompts experiments/connector-ab/scaffolds` shows that only arm A's prompts and `RUN.md` changed between rounds (3f9641b, c1f5feb). Ocean's and Backstage's `RUN.md` still read "How to run (fill this in)". Backstage's unchanged phase 1 took 29, 38 and 29 calls. The v3 phase-3 discarded scores belong to A (Seikika) and B (Ocean), not C (Backstage). **Outcome:** connector-ab v1 failed C1 and C2 and held C3, and v2 and v3 are overfitted and within noise. deploy-ab is inconclusive. **Protocol 2** is enforced by `maintainer-benchmark` rules `method-registered` and `sound-method`. `seikika test portal` gave 111 passed, 0 failed. Write-ups: [connector-ab](../../experiments/connector-ab/ADJUDICATION.md), [deploy-ab](../../experiments/deploy-ab/ADJUDICATION.md)
