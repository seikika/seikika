---
title: GitHub Actions standards
description: Check workflow security, pin third-party actions, and track GitHub Actions reliability.
sidebar:
  label: Overview
  order: 1
---

Use `github-actions` to check workflow syntax, permissions, and third-party action pins. It can also score recent run failures and durations on one branch.

## Configure the workflow checks

Install [Seikika 0.17.0](/start/versions/#build-a-tagged-example), `seikika-facts`, the [Runner connector](/connectors/runner/) and Node.js 22 or later. Install the GitHub connector and the versions of zizmor and actionlint reported by `seikika doctor`. For run history, provide `GITHUB_TOKEN` with Actions read access to the repository. [Pin and install a package](/packages/#pin-and-install)

Replace `acme` and `payments` with your GitHub organization and repository. Set `branch` if the branch differs from `main`.

```yaml
include:
  - package: github:seikika/seikika/packages/github-actions@v0.17.0
    with:
      githubOrg: acme
      githubRepo: payments
      workflows: [".github/workflows/*.y*ml", "actions/*/action.y*ml"]
```

## Verify the checks

From the checkout root, run `seikika report .seikika --skip github-actions` to check workflows without fetching live run history. Look for `ci-security` and `action-deps` and open the score for a known workflow or action. Run `seikika report .seikika` with the GitHub credential to see run-based checks in `ci-reliability` and `ci-speed`.

If workflow entities are missing, check the `workflows` globs. If a lint check is unknown, run `seikika doctor .seikika` and install the pinned tools. [Parameter reference](/packages/github-actions/reference/) · [Test portal](https://github.com/seikika/seikika/tree/v0.17.0/packages/github-actions/tests)
