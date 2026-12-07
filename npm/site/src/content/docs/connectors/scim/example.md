---
title: Worked example — Review who belongs to Checkout
description: "Bob is rotating off the checkout team."
sidebar:
  label: Worked example
  order: 3
---

Bob is rotating off the checkout team. Before changing access, the portal operator needs to know which system supplies Bob’s membership, and the team lead needs a way to check the result after provisioning.

## What the operator connects

The operator declares the remote `idp` connector and maps SCIM `group` records to portal groups. The provisioning service resolves member resource IDs against users it has already received. The portal’s authorization model consumes the resulting relationships. [Configuration reference](/connectors/scim/reference/)

## Read the result

From the root of the [v0.7.0 checkout](https://github.com/seikika/seikika/tree/v0.7.0), use the [matching CLI](/start/install/) to replay the packaged fixtures. Open the generated HTML file in your browser. The replay uses local sample data and needs no provider account. [Build the CLI](/start/install/#build-from-source)

```sh
seikika report examples/reference-portal --fixtures -o html --out scim-report.html
```

Open **Catalog → Group → checkout**. Under **Fields**, find `bob` in `members` and `group:payments` in `parent`. Both fields show `connector:idp`. The report captures the membership before the rotation.

![Review who belongs to Checkout in the Seikika fixture report for group:checkout](/connectors/screens/scim.png)

To check removal in a connected test portal, send the complete Checkout group from the identity provider without Bob, then reread the group as a permitted user. Check a policy that depends on this membership and account for other grants. The report replay shows only the original snapshot.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/reference-portal) · [Reference provisioning script](https://github.com/seikika/seikika/blob/main/examples/reference-portal/tools/scim_feed.py) · [Connector overview](/connectors/scim/)
