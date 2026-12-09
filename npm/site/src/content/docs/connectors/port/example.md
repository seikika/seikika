---
title: Worked example — Find ownership gaps across two Port catalogs
description: Find the service without a team and trace its source installation in a federated fixture report.
sidebar:
  label: Worked example
  order: 3
---

Acme and Globex each catalog a service named `billing`. Acme also catalogs `team/ledger`. A platform engineer wants to find the installation responsible for assigning the missing team.

Install the binaries and run the fixture tests from the setup guide. If you installed the release with mise, run the commands below from the directory with your pins. Put `mise exec --` before each command and use `seikika-source/examples/port-federation` as the portal path. If you built from source, run the commands as shown from the checkout root. [Port installation](/connectors/port/#install-port)

```sh
seikika test examples/port-federation
seikika report examples/port-federation --fixtures -o html --out report.html
```

Open the report and select `portentity:acme/service/team~2Fledger`. Under **Port entity ownership**, **Assigned team** fails because its Port team list is empty. The installation field identifies Acme as the source of the record.

Contact the Acme catalog owner to assign a team in Port or update the upstream mapping that supplies the entity. Run the report with live credentials to check that the new record reaches Seikika. [Connector overview](/connectors/port/) · [Configuration reference](/connectors/port/reference/)
