---
date: 2026-12-05
---

# Checklist triage round 2: real skills and batching

- [experiments/checklist-triage/real](../../experiments/checklist-triage/real/README.md), pre-registered
  in cbba174. 20 real skills, read from the repository by 19 fresh subagent sessions. The arms were
  three tiers at 5 subjects per session, the small and frontier tiers at 20, and the small tier at 1.
  Transcripts were checked for forbidden paths afterwards, and none was opened.
- Batching's cost bar is met. Per subject, the small tier at 5 costs 0.25× (final context) or 0.39×
  (all tokens) of the same tier at 1, and at 20 the uncached cost is about 11× lower than at 1.
  Accuracy waits for owner labels on 20 disagreements and 3 spot checks.
- Metering: the harness's per-session token figure is the final context size, not tokens processed.
  Usage is now summed per API message from each transcript, and round 1's figures are corrected.
