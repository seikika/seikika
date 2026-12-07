---
title: Worked example — Review an unprotected default branch
description: "The platform operator has an owner for checkout-web, but a service owner also needs to know whether changes to the default branch receive review."
sidebar:
  label: Worked example
  order: 3
---

The platform operator has an owner for checkout-web, but a service owner also needs to know whether changes to the default branch receive review. The reference portal asks both questions on its ownership scorecard. A repository can pass the ownership check and still fall short of silver.

## What the operator connects

In the manifest, the operator maps GitHub’s `repository` record to the Repository entity’s `defaultBranchProtected` field. The `codeowners` record supplies the rules that verify a team’s owner claim. The ownership scorecard checks those fields separately. [Configuration reference](/connectors/github/reference/)

## Read the result

From the root of the [v0.7.0 checkout](https://github.com/seikika/seikika/tree/v0.7.0), use the [matching CLI](/start/install/) to replay the packaged fixtures. Open the generated HTML file in your browser. The replay uses local sample data and needs no provider account. [Build the CLI](/start/install/#build-from-source)

```sh
seikika report examples/reference-portal --fixtures -o html --out github-report.html
```

Open **Catalog → Repository → checkout-web**. The entity has a verified owner and bronze ownership. Under **Ownership**, open **Branch protected**. It fails because the GitHub fixture reports an unprotected default branch.

![Review an unprotected default branch in the Seikika fixture report for repository:checkout-web](/connectors/screens/github.png)

The owner can review the repository’s ruleset in GitHub. After applying branch protection on the source branch, refresh the repository in a connected portal and check the same rule. A fixture replay always shows the committed snapshot.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/reference-portal) · [GitHub branch rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets) · [Connector overview](/connectors/github/)
