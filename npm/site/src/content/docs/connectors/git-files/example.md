---
title: Worked example — Trace the owner on a service page
description: "The payments team wants to keep its service description beside its code."
sidebar:
  label: Worked example
  order: 3
---

The payments team keeps its service description beside the code. If someone changes the owner in that file, who gets to review the change?

## What the operator connects

The operator reads `catalog-info.yaml` in the default, unsplit mode. The reference manifest maps `spec.owner` to an owner claim and `metadata.title` to the title. GitHub supplies the repository identity and the authority for accepting the claim. [Configuration reference](/connectors/git-files/reference/)

## Read the result

[Install Seikika](/start/install/) and run this command from the root of the Seikika source checkout. It builds an HTML report from local samples, so you can follow along without a provider account.

```sh
seikika report examples/reference-portal --fixtures -o html --out git-files-report.html
```

Open **Catalog → Repository → Payments API**. Its ID is `repository:payments-api`. Under **Fields**, compare **Owner claim** with **Ownership**. Select **View provenance** beside each value. The claim comes from `git:catalog-info`. The ownership comes from `authority:codeowners`, which verifies Payments.

![Trace the owner on a service page in the Seikika fixture report for repository:payments-api](/connectors/screens/git-files.png)

Open `repository:ledger` in the same report. Its descriptor also claims Payments, but the CODEOWNERS rule names Platform. An operator investigating the missing owner can ask the two teams which source needs correction.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/reference-portal) · [Backstage entity descriptors](https://backstage.io/docs/features/software-catalog/descriptor-format/) · [Connector overview](/connectors/git-files/)
