---
date: 2026-11-24
pr: 94
commit: 46db6f809d
---

# CI hosts apart from forges

**Context:** [forges.md](../design/forges.md) §4.7, D01M87T16JRH53YV6VVWM8PH169

The hybrid org's GHES forge names `ci: buildkite`, an `http` CI host: `seikika validate examples/federated-actions/hybrid-org` reports 0 errors, and a unit test resolves its GHES children to the Buildkite bridge and its GitHub.com and GitLab children to their forges' own CI. A federation test sends a child's CI through a fake `http` host speaking the executor protocol (`run`, `status`, `cancel`) and reads the run record from its result. Seven manifest cases cover an undeclared host, a duplicate or `none` name, a bad project template, a host of the wrong type and `ci` beside `forge`; `scripts/validate-parity.py` reports 42 checks, 0 mismatches. `scripts/m5-acceptance.sh` and `scripts/gitlab-acceptance.sh` (GitLab CE 19.6.1) pass unchanged, so forges without `ci` still build in their own CI
