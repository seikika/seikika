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
- Repeat runs (registered in 764aca4): stability 0.89–0.91 at 5 subjects per session, 0.85 for the
  frontier tier and 0.83 for the small tier at 20. Mid and frontier agree within that noise, and small
  and frontier don't. The frontier tier's fail count moved from 13 to 21 between identical runs.
- Priced per API message at each tier's list rates on 2026-12-05, cost per subject relative to the
  frontier tier at 5 is: mid at 5 0.53, frontier at 20 0.37, small at 1, 5 and 20 0.16, 0.08 and 0.05.
  Batch size moves cost about as much as tier does.
- Addendum 2 (registered in 4a4de1f): the mid tier at 20, run twice. Stability 0.89; each pairing
  with the mid tier at 5 agrees on 71–73 of 80 (bar 69), and with the frontier runs on 70–75. Cost
  per subject 0.24 of the frontier tier at 5. Both transcripts clean.
- 6 of 19 small-tier sessions called a session-management tool with a placeholder id (denied), against
  0 of 26 mid and frontier sessions.
- §6.1 step 4: the `no-obvious-gap` cluster is on a criterion retired on 2026-12-03 (837048c). The
  live `rubric-quality` cluster (`answerable` and `stable-subject`, 6 of 8 fail each) was read: each
  fail names a distinct, quoted defect. Two were verified by hand (`.seikika/standards/storybook.yaml`
  names no source; `crates/seikika-connector-workspace/src/data.rs` drops `#anchor` before hashing).
