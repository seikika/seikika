---
title: Worked example — Find the group behind the store project
description: "An engineer has a GitLab project called store and needs its place in a four-level group hierarchy."
sidebar:
  label: Worked example
  order: 3
---

An engineer has a GitLab project called store and needs its place in a four-level group hierarchy. Reading the short name loses the information that distinguishes this store from any other project with the same name.

## What the operator connects

The operator maps a project by numeric ID and maps its namespace to a Group. A second mapping connects each subgroup to its parent. The nested-monorepo example contains four group records and one project. Its remote fixture declaration supports replay. For a live first-party binary use the in-image configuration in the reference. [Configuration reference](/connectors/gitlab/reference/)

## Read the result

From the root of the [v0.7.0 checkout](https://github.com/seikika/seikika/tree/v0.7.0), use the [matching CLI](/start/install/) to replay the packaged fixtures. Open the generated HTML file in your browser. The replay uses local sample data and needs no provider account. [Build the CLI](/start/install/#build-from-source)

```sh
seikika report examples/nested-monorepo/.seikika --fixtures -o html --out gitlab-report.html
```

Open **Catalog → Project → 71**. The path ends in `payments/platform/store`. Under **Related entities**, follow the outgoing `namespace` link to `group:acme/commerce/payments/platform`. Follow the parent links through payments and commerce to acme.

![Find the group behind the store project in the Seikika fixture report for project:71](/connectors/screens/gitlab.png)

An engineer can use that path to find the right group in GitLab. If the relation is missing in a live portal, check that the group records are visible to the token and that the manifest maps `project.namespace` to the same ID format it uses for groups.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/nested-monorepo) · [GitLab groups and subgroups](https://docs.gitlab.com/user/group/subgroups/) · [Connector overview](/connectors/gitlab/)
