---
title: Worked example — Find a GitLab repository by ID
description: Replay a GitLab project and find its current path and forge link in the catalog.
sidebar:
  label: Worked example
  order: 3
---

You have a GitLab project number, `42`, and need the current path. Use the checkout from the [Parameter reference](/packages/repository-catalog/reference/) to run the fixture tests and build an offline report.

```sh
seikika test packages/repository-catalog/tests
seikika test packages/repository-catalog/tests/github
seikika report packages/repository-catalog/tests --fixtures -o html --out report.html
```

Open `report.html` and select `repository:gitlab/gitlab.com/42` under Repository. The fixture identifies the project as `acme/commerce` and gives its current GitLab URL. Use the catalog ID when recording a reference to this project.

![The repository detail lists the acme/commerce path and its GitLab URL.](/packages/screens/repository-catalog.png)

[Package overview](/packages/repository-catalog/)
