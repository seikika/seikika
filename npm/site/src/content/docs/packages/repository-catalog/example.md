---
title: Worked example — Find a repository by ID
description: Replay GitLab and GitHub inventory and find each repository’s current path and forge link.
sidebar:
  label: Worked example
  order: 3
---

A platform operator needs the current path and URL of repository 42. Install the CLI and open the root of the Seikika source checkout at the revision in the package reference. These examples read sample records from disk and run without a forge token. [Install Seikika](/start/install/) · [Package source pin](/packages/repository-catalog/reference/)

## GitLab

```sh
seikika test packages/repository-catalog/tests
seikika report packages/repository-catalog/tests --fixtures -o html --out report.html
```

Open `report.html` and select **acme/commerce** under **Repository**. The detail page shows `repository:gitlab/gitlab.com/42`. Under **Where does it live?** the URL is `https://gitlab.com/acme/commerce`. Use the catalog ID when recording a reference to this project.

![The repository detail lists the acme/commerce path and its GitLab URL.](/packages/screens/repository-catalog.png)

## GitHub

```sh
seikika test packages/repository-catalog/tests/github
seikika report packages/repository-catalog/tests/github --fixtures -o html --out github.html
```

Open `github.html` and select **acme/checkout-monorepo** under **Repository**. Its ID is `repository:github/github.com/42` and its URL is `https://github.com/acme/checkout-monorepo`. The fixture uses the same numeric ID as the GitLab project. The forge and instance in each catalog ID distinguish the two repositories.

[Package overview](/packages/repository-catalog/)
