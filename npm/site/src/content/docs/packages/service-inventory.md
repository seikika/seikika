---
title: Service inventory
description: List the owners, lifecycle and source repositories of services declared in Git.
sidebar:
  label: Overview
  order: 1
---

To look up a service by name and find the team responsible for it, install the Workspace connector and include `service-inventory` in your manifest. Copy the source pin from the [parameter reference](/packages/service-inventory/reference/). Unless you set `root`, the package starts in the directory where you run Seikika. [Pin and install a package](/packages/#pin-and-install)

In that checkout, create `catalog/services.yaml` with a list of services.

```yaml
- id: checkout
  title: Checkout
  owner: group:payments
  lifecycle: production
  repository: repository:gitlab/gitlab.com/42
```

Give each service a unique lowercase ID and keep it when you rename the service. Choose `experimental`, `production`, or `deprecated` as its lifecycle. The repository field can refer to a catalog entry. Omit it when a service has no cataloged repository.

Use one declaration of `Service` per portal. If you also need environment, deployment, and telemetry data, use the full service catalog package. [Service catalog](/packages/service-catalog/)
