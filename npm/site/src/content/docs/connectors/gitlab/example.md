---
title: Worked example — Find the group behind the store project
description: "An engineer has a GitLab project called store and needs its place in a four-level group hierarchy."
sidebar:
  label: Worked example
  order: 3
---

You’ve found a GitLab project called `store`. Before you send the team a link, trace its path through four levels of groups. Another group can have a `store` of its own.

## What the operator connects

The operator maps a project by numeric ID and maps its namespace to a Group. A second mapping connects each subgroup to its parent. The nested-monorepo example contains four group records and one project. The example declares the connector with `runtime: remote` and replays its fixtures. To read GitLab live with the first-party binary, use the `in-image` declaration in the configuration reference. [Configuration reference](/connectors/gitlab/reference/)

## Read the result

[Install Seikika](/start/install/) and run this command from the root of the Seikika source checkout. It builds an HTML report from local samples, so you can follow along without a provider account.

```sh
seikika report examples/nested-monorepo/.seikika --fixtures -o html --out gitlab-report.html
```

Open **Catalog → Project → 71**. The path ends in `payments/platform/store`. Under **Every field**, follow the **Namespace** link to `acme/commerce/payments/platform`. On each group's page, follow **Parent** through payments and commerce to acme.

![Find the group behind the store project in the Seikika fixture report for project:71](/connectors/screens/gitlab.png)

An engineer can use that path to find the right group in GitLab. If the relation is missing in a live portal, check that the group records are visible to the token and that the manifest maps `project.namespace` to the same ID format it uses for groups.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/nested-monorepo) · [GitLab groups and subgroups](https://docs.gitlab.com/user/group/subgroups/) · [Connector overview](/connectors/gitlab/)
