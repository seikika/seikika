---
title: Repository catalog
description: List source repositories with stable identities and links to GitLab or GitHub.
sidebar:
  label: Overview
  order: 1
---

A project can move to a new group and take on a new path and URL. Its catalog ID stays the same because it uses the forge, the installation and the provider’s numeric ID.

Name one forge connector in the `repository-catalog` include and choose a stable `instance` for that installation. Use the source pin in the [parameter reference](/packages/repository-catalog/reference/). [Pin and install a package](/packages/#pin-and-install)

## GitLab

Set the package's `connector` to `forge`, its `instance` to `gitlab.com`, and use the default `record` of `project`. Install the GitLab connector and set `GITLAB_TOKEN` to a token with `read_api`. The connector lists active projects in the group scope, including subgroups and shared projects. [GitLab connector](/connectors/gitlab/)

```yaml
connectors:
  - name: forge
    package: builtin:gitlab
    runtime: in-image
    config: {group: acme, token: '${env:GITLAB_TOKEN}', kinds: [project]}
    records: [project]
    freshness: {project: 1h}
```

## GitHub

Set `connector` to `forge`, `instance` to `github.com`, and `record` to `repository-inventory`. Install the GitHub connector and set `GITHUB_TOKEN` with repository metadata read access. The connector resyncs the organization repository list. [GitHub connector](/connectors/github/)

```yaml
connectors:
  - name: forge
    package: builtin:github
    runtime: in-image
    config: {org: acme, token: '${env:GITHUB_TOKEN}', inventory: [repository-inventory]}
    records: [repository-inventory]
    freshness: {repository-inventory: 1h}
```

Set `freshness` on a running portal to refresh the inventory after repositories move. For a self-managed forge, configure the connector's API URL and use a distinct `instance` value, such as `gitlab.example.com`. Review catalog visibility before publishing inventory. If a portal already declares `Repository`, migrate the existing references and score history along with its kind definition.
