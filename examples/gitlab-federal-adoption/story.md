---
title: Adopt federal standards in a GitLab team
description: Start with group-wide scoring, adopt locally, then verify a shared standard upgrade in both portals.
tool: GitLab Repository API and local files
evidence:
  label: GitLab acceptance workflow history
  url: https://github.com/seikika/seikika/actions/workflows/ci.yml
---

The platform team already checks four GitLab projects against a shared delivery standard. Payments wants to check its own runbooks too. Does the platform team need to take that on?

Payments adopts the shared package in its own checkout and maintains the runbook standard there. The federal portal keeps scoring the same project ID with its existing rules.

[Build and run the example](README.md) to browse these checkpoints in order.

| Checkpoint | Federal view | Payments view |
| --- | --- | --- |
| **01 Baseline** | Four repositories. Payments and Ledger meet both handoff requirements. Docs has a README only. The empty project stays visible with unknown evidence. | Payments has no local portal. |
| **02 Adoption** | One Repository entry for Payments, one Repository readiness scorecard, and a Payments runbook card sourced from the team. | Federal and team standards are labelled. Repository readiness compares Payments with three peers, including the unverified project. |
| **03 Rollout** | Delivery 2.0.0 adds a Security contact card and a new handoff condition. Ledger is the only project meeting the new campaign. The portal flags Payments' older package. | The version warning identifies the local and federal releases. The fleet comparison is unavailable until the versions match. Local 1.0.0 results and the runbook remain available. |
| **04 Catch-up** | The Payments publication uses 2.0.0 and the federal cards each have one identity. | The fleet comparison is available again. The new Security contact card shows that Payments needs a security policy. |
| **05 Regression** | Removing CODEOWNERS in the Payments checkout leaves the federal score at owned. The score drops to documented after the deletion is committed on the GitLab default branch. | The worktree scan catches the drop immediately. After the federal rescan both views show documented. |

## Use the same policy in both places

The [federal package](standards/) owns the Repository kind and scoring rules. The example
commits both versions to a separate GitLab repository and vendors the exact commit selected by
each portal. The team extends the kind through the `payments` namespace and adds its
[runbook standard](team.yaml). A generated
[repository skill](../../npm/site/src/content/docs/operators/compiled-skills.md)
gives local agents the resolved rules, fixes and ownership from the same package.

The federal scanner pages through owned active projects, resolves the default-branch SHA and
reads root tree metadata at that SHA. It reads two kinds of GitLab metadata per populated
project, with extra requests for additional pages, and downloads no repository content. The
checkout scanner checks the same file names with `lstat` and also reads the team runbook.
Regular files pass. Symlinks and directories fail the presence requirement. A project with no
scan result remains in the fleet as unknown. The GitLab project ID is stable across renames on
one GitLab instance. Use explicit aliases and a verified publisher identity when combining
instances.

Use a group-scoped read credential for regular federation scans. The acceptance harness uses
its disposable operator credential to seed projects and exercise the API. For large fleets,
cache observations by project ID and commit SHA, and compare the observed inventory with an
independent project roster. Group listing covers the projects the scanner credential can see.
The example's presence checks leave content quality to the owning teams.

## Publish in both directions

Publish an audience-reviewed federal snapshot for team comparisons. Publish a separate team
snapshot back upward, without embedding that federal snapshot. This keeps the payload bounded
and avoids republishing a fleet cohort to a different audience. Each portal declares which report
source it uses, and an explicit catalog alias identifies the same project on both sides. The
federal score remains backed by the federal scanner. Team evidence and the team standard travel
with the team publication.

The portal compares the pinned version and a fingerprint of the resolved shared kind and
scorecard definitions. Team-owned fields in extension namespaces do not invalidate the base
kind contract. A pin mismatch calls for updating the package and rerunning the report. A same
version with a different fingerprint calls for checking the package content and its parameters.
The federal report carries the evidence observation time, so reading an old artifact again does
not renew its freshness. Pin publication provenance and review
audiences before distributing real fleet snapshots.

## Keep the checkpoints executable

Keep one release timeline and one set of source fixtures. Evaluate every checkpoint with the
current Seikika build. Store expected IDs, rule outcomes and denominators next to the replay.
Keep full HTML and raw reports as CI artifacts. These reports include acquisition revisions,
publication timestamps and GitLab-generated IDs, so the tests compare stable invariants and
meaning rather than bytes.

Use the browser suite for reader tasks. It opens the federal card after adoption, finds the
team card, drills into the one Payments repository, reads the peer denominator, and follows
the transition from version warning to a comparable score. Repeat these tasks at narrow and
wide widths. Keep the distinct scanner-parity, trust-boundary and rollout assertions in the
data suite, where a regression identifies the failing checkpoint.

The current report contract covers direct links and a shared base-kind contract. For a fleet
with multiple distribution channels, automate pinned package retrieval from GitLab and declare
any shared extension namespaces as their own versioned contract. Check a breaking or stricter
standard in a parallel publication before changing the authority readers use.

[Report source audiences and shared standards](../../docs/design/federated-storage.md#shared-standards) ·
[Standards rollout design](../../docs/design/federation-evolution.md#43-standards)
