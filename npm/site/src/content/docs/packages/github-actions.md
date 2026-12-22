---
title: GitHub Actions standards
description: Check workflow security, pin third-party actions, and track GitHub Actions reliability.
sidebar:
  label: Overview
  order: 1
---

Use `github-actions` to check workflow syntax, permissions, and third-party action pins. It can also score recent run failures and durations on one branch.

## Configure the workflow checks

This example uses the [0.16.0 CLI and connectors](/start/versions/#build-a-tagged-example). For newer packages, see [checkout changes](/start/versions/#upgrade-checkout-packages). You need the CLI and the Workspace, Runner, and GitHub connectors. Install the versions of zizmor and actionlint reported by `seikika doctor`. For run history, provide `GITHUB_TOKEN` with Actions read access to the repository. [Connector directory](/connectors/) · [Pin and install a package](/packages/#pin-and-install)

Replace `acme` and `payments` with your GitHub organization and repository. Set `branch` if the branch differs from `main`. If you already have a connector named `workspace`, merge the workflow settings and record kinds into it.

```yaml
include:
  - package: github:seikika/seikika/packages/github-actions@v0.16.0
    with: {githubOrg: acme, githubRepo: payments}
connectors:
  - name: workspace
    package: builtin:workspace
    runtime: in-image
    config:
      crates: false
      workflows: [.github/workflows/*.y*ml, actions/*/action.y*ml]
    records: [workflow, action-ref]
```

## Verify the checks

From the checkout root, run `seikika report .seikika --skip github-actions` to check workflows without fetching live run history. Look for `ci-security` and `action-deps` and open the score for a known workflow or action. Run `seikika report .seikika` with the GitHub credential to see run-based checks in `ci-reliability` and `ci-speed`.

If workflow entities are missing, check the workspace globs. If a lint check is unknown, run `seikika doctor .seikika` and install the pinned tools. [Parameter reference](/packages/github-actions/reference/) · [Test portal](https://github.com/seikika/seikika/tree/v0.16.0/packages/github-actions/tests)
