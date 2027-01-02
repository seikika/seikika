---
title: Worked example — Review who belongs to Checkout
description: "Bob is rotating off the checkout team."
sidebar:
  label: Worked example
  order: 3
---

Bob is leaving the checkout team. Where should you remove his membership? Once the identity provider sends its update, the team lead can check that the change reached the portal.

## What the operator connects

The operator declares the remote `idp` connector and maps SCIM `group` records to portal groups. The provisioning service resolves member resource IDs against users it has already received. The portal’s authorization model consumes the resulting relationships. [Configuration reference](/connectors/scim/reference/)

## Read the result

[Install Seikika](/start/install/) and run this command from the root of the Seikika source checkout. It builds an HTML report from local samples, so you can follow along without a provider account.

```sh
seikika report examples/reference-portal --fixtures -o html --out scim-report.html
```

Open **Catalog → Group → checkout**. Under **Fields**, find `bob` in **Members** and **Payments** in **Parent**. Select **View provenance** beside each value to see its source, `connector:idp`. The report captures the membership before the rotation.

![Review who belongs to Checkout in the Seikika fixture report for group:checkout](/connectors/screens/scim.png)

To check removal in a connected test portal, send the complete Checkout group from the identity provider without Bob, then reread the group as a permitted user. Check a policy that depends on this membership and account for other grants. The report replay shows only the original snapshot.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/reference-portal) · [Reference provisioning script](https://github.com/seikika/seikika/blob/main/examples/reference-portal/tools/scim_feed.py) · [Connector overview](/connectors/scim/)
