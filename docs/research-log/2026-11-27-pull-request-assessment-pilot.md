---
date: 2026-11-27
pr: 145
commit: 55c71eef2f
---

# Pull request assessment pilot

- Ran the planner against pinned report, onboarding, acceptance, and SDK changes with the pilot policy attached to a disposable copy of each base. Each selected its expected check. Ran planning, evidence collection, and delegation end to end with the real onboarding and acceptance probes and a fixture adapter. An exact repeat reused the admission record. [Pilot design](../design/pr-assessments.md)
- Replayed all seven historical cases. The current CLI rejected duplicate criterion verdicts and reported a bound assessment stale after a rubric edit. The historical assessment without a rubric hash retained its subject-only behavior. [Historical replay](../../experiments/assessment-replay/README.md)
- Passed 280 Storybook views. A temporary build that restored the two historical defects failed all eight targeted views. Passed 332 Rust tests, seven Python pilot tests, 142 self-portal expectations, and the strict report ratchet. Adapter execution and usage validation used fixtures.
