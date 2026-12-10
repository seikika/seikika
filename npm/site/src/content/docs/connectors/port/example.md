---
title: Worked example — Find ownership gaps across two Port catalogs
description: Find the service without a team and trace its source installation in a federated fixture report.
sidebar:
  label: Worked example
  order: 3
---

Acme and Globex each catalog a service named `billing`. Acme also catalogs `team/ledger`. A platform engineer wants to find the installation responsible for assigning the missing team.

Follow the [Port installation guide](/connectors/port/#install-port) to install the binaries and get the example from the matching release. From the directory with your mise pins, generate a report from the fixture records.

```sh
portal=seikika-source/examples/port-federation
mise exec -- seikika report "$portal" --fixtures -o html --out report.html
```

If you built from source, run these commands from the checkout root with the binaries on your `PATH`.

```sh
seikika test examples/port-federation
seikika report examples/port-federation --fixtures -o html --out report.html
```

Open the report and select **Ledger** under **Port entity** on the overview. The entity ID is `portentity:acme/service/team~2Fledger`. Under **Port entity ownership**, **Assigned team** fails because its Port team list is empty. Under **Every field**, **Port installation** is `acme`.

Contact the Acme catalog owner to assign a team in Port or update the upstream mapping that supplies the entity. Run the report with live credentials to check that the new record reaches Seikika. [Connector overview](/connectors/port/) · [Configuration reference](/connectors/port/reference/)
