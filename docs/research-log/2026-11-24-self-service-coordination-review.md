---
date: 2026-11-24
pr: 86
commit: 768751b20f
---

# Self-service coordination review

**Context:** D01M86BY3YQX3SA1W99QXF1QA1H, [self-service-review.md](../self-service-review.md)

An agent that designed and built none of it reviewed `cursor/federated-actions-f7e8` at `117c608`, adversarially, with malicious child manifests, a GitHub API double and concurrent REST calls. It reproduced two critical findings: a child chose the API and token the parent dispatched with, and a `local` child ran in the server's process with its environment. It reported 9 high, 10 medium and 3 low findings, including an approval race (2 approvals, 2 executions) and a lost cancel. After the fixes, the reviewer's race script, rerun against the served example org, gave 0 of 8 double executions and 0 of 8 lost cancels. The same races now run in `scripts/m5-acceptance.sh` step 7 (4 each). Adding them found that two previews in one second shared a confirm token, so a server refused the second as `token-used`; each token now carries a nonce. Two mutations (accepting a child's `api`, dropping `env_clear`) each fail a new unit test. `scripts/m5-acceptance.sh` passes all seven steps with no network or Postgres; it is now in CI

**Notes:** Q12 (a separate Unix user for executors) is still open. Deferred findings are listed with reasons in the review
