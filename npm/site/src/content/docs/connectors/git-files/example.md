---
title: Worked example — Trace the owner on a service page
description: "The payments team wants to keep its service description beside its code."
sidebar:
  label: Worked example
  order: 3
---

The payments team wants to keep its service description beside its code. The operator also wants an owner claim to have a reviewer who can speak for the repository. The reference portal joins a Git descriptor with GitHub’s repository and CODEOWNERS records.

## What the operator connects

The operator reads `catalog-info.yaml` in the default, unsplit mode. The reference manifest maps `spec.owner` to an owner claim and `metadata.title` to the title. GitHub supplies the repository identity and the authority for accepting the claim. [Configuration reference](/connectors/git-files/reference/)

## Read the result

From a Seikika source checkout, run the CLI against the packaged fixtures. Open the generated HTML file in your browser. The replay uses local sample data and needs no provider account. [Install Seikika](/start/install/)

```sh
seikika report examples/reference-portal --fixtures -o html --out git-files-report.html
```

Open **Catalog → Repository → Payments API**. Its ID is `repository:payments-api`. Under **Fields**, compare **Owner claim** with **Ownership**. Select **View provenance** beside each value. The claim comes from `git:catalog-info`. The ownership comes from `authority:codeowners`, which verifies Payments.

![Trace the owner on a service page in the Seikika fixture report for repository:payments-api](/connectors/screens/git-files.png)

Open `repository:ledger` in the same report. Its descriptor also claims Payments, but the CODEOWNERS rule names Platform. An operator investigating the missing owner can ask the two teams which source needs correction.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/reference-portal) · [Backstage entity descriptors](https://backstage.io/docs/features/software-catalog/descriptor-format/) · [Connector overview](/connectors/git-files/)
