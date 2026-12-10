---
title: Worked example — Find the group behind the store project
description: "An engineer has a GitLab project called store and needs its place in a four-level group hierarchy."
sidebar:
  label: Worked example
  order: 3
---

An engineer has a GitLab project called store and needs its place in a four-level group hierarchy. Reading the short name loses the information that distinguishes this store from any other project with the same name.

## What the operator connects

The operator maps a project by numeric ID and maps its namespace to a Group. A second mapping connects each subgroup to its parent. The nested-monorepo example contains four group records and one project. The example declares the connector with `runtime: remote` and replays its fixtures. To read GitLab live with the first-party binary, use the `in-image` declaration in the configuration reference. [Configuration reference](/connectors/gitlab/reference/)

## Read the result

From a Seikika source checkout, run the CLI against the packaged fixtures. Open the generated HTML file in your browser. The replay uses local sample data and needs no provider account. [Install Seikika](/start/install/)

```sh
seikika report examples/nested-monorepo/.seikika --fixtures -o html --out gitlab-report.html
```

Open **Catalog → Project → 71**. Under **Every field**, check that **Path** ends in `payments/platform/store`. Follow the **Namespace** link to `acme/commerce/payments/platform`. On the group page, **Related entities → Incoming → Namespace** links back to `project:71`. Follow **Parent** under **Every field** to trace the group through payments and commerce to acme.

![Project 71 has path acme/commerce/payments/platform/store and links to acme/commerce/payments/platform in its Namespace field.](/connectors/screens/gitlab.png)

An engineer can use that path to find the right group in GitLab. If the relation is missing in a live portal, check that the group records are visible to the token and that the manifest maps `project.namespace` to the same ID format it uses for groups.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/nested-monorepo) · [GitLab groups and subgroups](https://docs.gitlab.com/user/group/subgroups/) · [Connector overview](/connectors/gitlab/)
