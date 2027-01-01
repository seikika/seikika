---
title: Worked example — Review an unprotected default branch
description: "The platform operator has an owner for checkout-web, but a service owner also needs to know whether changes to the default branch receive review."
sidebar:
  label: Worked example
  order: 3
---

The catalog lists an owner for `checkout-web`. Does GitHub also protect the default branch? The reference portal checks both before it awards silver.

## What the operator connects

In the manifest, the operator maps GitHub’s `repository` record to the Repository entity’s `defaultBranchProtected` field. The `codeowners` record supplies the rules that verify a team’s owner claim. The ownership scorecard checks those fields separately. [Configuration reference](/connectors/github/reference/)

## Read the result

[Install Seikika](/start/install/) and run this command from the root of the Seikika source checkout. It builds an HTML report from local samples, so you can follow along without a provider account.

```sh
seikika report examples/reference-portal --fixtures -o html --out github-report.html
```

Open **Catalog → Repository → Checkout web app**. Its ID is `repository:checkout-web`. The entity has a verified owner and bronze ownership. Under **Ownership**, open **Branch protected**. It fails because the GitHub fixture reports an unprotected default branch.

![Review an unprotected default branch in the Seikika fixture report for repository:checkout-web](/connectors/screens/github.png)

The owner can review the repository’s ruleset in GitHub. After applying branch protection on the source branch, refresh the repository in a connected portal and check the same rule. A fixture replay always shows the committed snapshot.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/reference-portal) · [GitHub branch rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets) · [Connector overview](/connectors/github/)
