---
date: 2026-11-24
pr: 86
commit: 768751b20f
---

# Action cases in `seikika test`, from round 3's friction

**Context:** `examples/federated-actions/minimal-repo`

`seikika test .seikika` in a fresh clone of the minimal repo ran its four cases in 0.4 s and passed: bob's approval landed `CODE_OF_CONDUCT.md` with the exact content; an invalid contact ended `invalid`; ann's and carol's approvals were refused and the run stayed `awaiting_approval`; a `rejectPush` hook failed the run with its message. The real origin's `main` was the same commit before and after, and no scratch directory was left in `/tmp`. Editing each expectation (the content, the state, the refused list, the error text) failed that case with the difference. `scripts/m5-acceptance.sh` step 9 runs the same cases and checks the origin is unchanged. A change whose base already has its content now succeeds without a commit; a unit test checks that a base that moved or cannot be fetched fails it. `skills-ref validate` (agentskills) passes on the `test` and `run` skills
