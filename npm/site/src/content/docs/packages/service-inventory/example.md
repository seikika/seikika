---
title: Worked example — Find the owner of Checkout
description: Replay a declared service and inspect its owner and lifecycle.
sidebar:
  label: Worked example
  order: 3
---

Checkout needs attention. Which team should you contact?

Run the tests and build an offline report from the checkout in the [parameter reference](/packages/service-inventory/reference/).

```sh
seikika test packages/service-inventory/tests
seikika report packages/service-inventory/tests --fixtures -o html --out report.html
```

Open `report.html` and select `service:checkout` under Service. Under **What is it?**, the fixture shows `group:payments` as the accountable team and `production` as the lifecycle. Confirm the team against the declaration before assigning incident work.

![Checkout shows the Payments owner and the production lifecycle.](/packages/screens/service-inventory.png)

[Package overview](/packages/service-inventory/)
