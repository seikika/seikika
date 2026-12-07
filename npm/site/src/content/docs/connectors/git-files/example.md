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

From the root of the [v0.7.0 checkout](https://github.com/seikika/seikika/tree/v0.7.0), use the [matching CLI](/start/install/) to replay the packaged fixtures. Open the generated HTML file in your browser. The replay uses local sample data and needs no provider account. [Build the CLI](/start/install/#build-from-source)

```sh
seikika report examples/reference-portal --fixtures -o html --out git-files-report.html
```

Open **Catalog → Repository → payments-api**. The heading is **Payments API**. Under **Fields**, compare `ownerClaim` from `git:catalog-info` with `ownership` from `authority:codeowners`. The latter verifies `group:payments`.

![Trace the owner on a service page in the Seikika fixture report for repository:payments-api](/connectors/screens/git-files.png)

Open `repository:ledger` in the same report. Its descriptor also claims Payments, but the CODEOWNERS rule names Platform. An operator investigating the missing owner can ask the two teams which source needs correction.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/reference-portal) · [Backstage entity descriptors](https://backstage.io/docs/features/software-catalog/descriptor-format/) · [Connector overview](/connectors/git-files/)
