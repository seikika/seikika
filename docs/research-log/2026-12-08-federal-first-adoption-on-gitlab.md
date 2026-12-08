---
date: 2026-12-08
---

# Federal-first adoption on GitLab

## Question

Can a federal portal score a GitLab fleet before adoption and retain one federal score for each
repository while a team adds its own checks and upgrades independently?

## Evidence

Ran the [example replay](../../examples/gitlab-federal-adoption/acceptance-gitlab.py) on GitLab CE
19.6.1 with Chromium at desktop and mobile widths. The clean Payments checkout produced the
same repository fact values, rule outcomes, and default-branch revision as the API scanner.
The federal campaign initially passed two of four projects. The federal report kept one Payments
catalog entry and one Repository readiness card when Payments published its extension.

Payments compared its local score with three peers, with the empty project counted as unverified.
The federal package's second GitLab commit added Security contact. A team still pinned to the
first commit saw the version mismatch and lost its peer comparison. Upgrading restored the
comparison and exposed the missing security policy. Generated agent guidance came from the
package version the checkout evaluated.

The working-copy deletion of CODEOWNERS changed the local result. The federal result changed
only after the GitLab commit. A failing Payments runbook remained a Payments result. Additional
controls blocked the benchmark for an old observation and for different definitions advertised
under the same version. An invalid source reference was rejected at manifest validation.

The browser followed scorecard and catalog links, checked the version warning and the return of the
benchmark, and checked for horizontal overflow and WCAG violations in the warning at both widths.
An independent peer exercised the rendered routes and identified attribution, audience and
freshness gaps that the implementation addresses.

## Limits

The acceptance uses disposable GitLab repositories and staged report publications. It checks
presence and file type at the repository root. Deployment credentials, retention policy and
production fleet coverage remain operator choices.

[Checkpoint walkthrough](../../examples/gitlab-federal-adoption/story.md) ·
[Shared standards decision](../decisions/D01M9B0BAC7RW41SFP4631CCCC2.md)
