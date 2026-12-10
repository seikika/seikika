---
title: Worked example — Find the owner of Checkout
description: Replay a declared service and inspect its owner and lifecycle.
sidebar:
  label: Worked example
  order: 3
---

A responder needs to find the team responsible for Checkout. Install the CLI and open the root of the Seikika source checkout at the revision in the package reference. Run the tests and generate an offline report from the sample data. [Install Seikika](/start/install/) · [Package source pin](/packages/service-inventory/reference/)

```sh
seikika test packages/service-inventory/tests
seikika report packages/service-inventory/tests --fixtures -o html --out report.html
```

Open `report.html` and select **Checkout** under **Service**. The detail page shows its stable ID, `service:checkout`. Under **What is it?**, the **Accountable team** is `group:payments` and the **Lifecycle** is `production`. The **Owner platform (portal owner)** label identifies the portal owner. Confirm the accountable team in `packages/service-inventory/tests/catalog/services.yaml` before assigning incident work.

![Checkout shows the Payments owner and the production lifecycle.](/packages/screens/service-inventory.png)

[Package overview](/packages/service-inventory/)
