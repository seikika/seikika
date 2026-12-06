---
date: 2026-11-24
pr: 88
commit: 36c22e91d5
---

# Forges on a real GitLab

**Context:** [forges.md](../design/forges.md) §6, D01M87AXG095Q0Z0DGGTKYYAM7Y

GitLab CE 19.6.1 (`gitlab/gitlab-ce:19.6.1-ce.0`) and GitLab Runner (shell executor) in Docker from `scripts/gitlab/harness.sh`; `scripts/gitlab-acceptance.sh` steps 0–8 passed in 52–54 s warm on a 4-vCPU VM: repo portals read by URL from GitLab projects, merge requests opened, merged and observed (including squash merges), a `ci` child run in its own pipeline through the shipped `.gitlab-ci.yml` with its `spec:inputs` and the run record as an artifact, hostile inputs and protected `main` refused, a plain-git child beside them, and approvals by a GitLab group read by `seikika-connector-gitlab`, which passed the conformance kit against the real API; removing a member in GitLab removed their approval at the next run. Real runs found eight defects a test double had not; each is fixed and covered by a step (forges.md §6). GitHub Enterprise Server is covered by unit tests of the forge seams only
