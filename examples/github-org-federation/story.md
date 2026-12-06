---
title: Find GitHub Actions workflows with outstanding findings
description: Trace a workflow finding to a line in a pinned file and compare security scores across repositories in a GitHub organization.
tool: zizmor
fixtureReport: true
evidence:
  label: Published public organization snapshot
  url: https://seikika.com/demo/organization/
---

An organization administrator can inventory workflows before individual repositories have a Seikika portal. The workspace connector lists repositories, resolves their default branch commits and reads workflow blobs through GitHub's Git Database API. The operator runs zizmor offline against the retrieved files. Each workflow carries its source repository, commit, findings and audit status.

## Trace a finding

Open the fixture scorecards and select **zizmor workflow audit**. A clean workflow reaches gold. A workflow with a low-severity finding reaches silver. An incomplete audit leaves the rule unknown. Inspect the workflow path and line recorded in the fixture. To open a real pinned file, use the source link in the organization’s published snapshot. Compare a later snapshot after the owner fixes the finding. [Browse the public organization](https://seikika.com/demo/organization/)

## Verify the fixture

From a source checkout with the CLI built, run:

```sh
target/debug/seikika validate examples/github-org-federation
target/debug/seikika test examples/github-org-federation
target/debug/seikika report examples/github-org-federation --fixtures -o web --out /tmp/org-workflows
```

Open `/tmp/org-workflows/index.html`. The fixture checks include clean, low-severity, high-severity and unavailable audits. For a live audit, install the pinned zizmor binary and provide GitHub credentials with read access to the organization’s repositories. This federal workflow scorecard measures zizmor findings. The repository CI package also supports actionlint. [Run the live example and reconcile a child publication](https://github.com/seikika/seikika/tree/main/examples/github-org-federation) · [GitHub Git Database API](https://docs.github.com/en/rest/git) · [zizmor audits](https://docs.zizmor.sh/audits/)
