---
title: Worked example — Investigate a red default branch
description: "A CI owner is deciding whether an unstable default branch needs attention before another merge."
sidebar:
  label: Worked example
  order: 3
---

A workflow on `main` failed. Before you hold the next merge, check how often the same thing happened in the recent runs the fixture captured.

## Replay the fixture

[Install Seikika 0.23.0](/start/versions/#build-a-tagged-example) and check out the [v0.23.0 source](https://github.com/seikika/seikika/tree/v0.23.0). From the repository root, test the fixture and build a report from the same records.

```sh
seikika test packages/github-actions/tests
seikika report packages/github-actions/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `workflow:.github/workflows/ci.yml` in the catalog. The fixture reports 11 consecutive failures. Of the last 12 decided runs, 92% failed on their first attempt. The evidence includes links to failed runs.

![The reliability rule records eleven failed runs in a row on main.](/packages/screens/github-actions.png)

Use the linked runs to investigate a shared failure before tuning the threshold. Check the branch and observation window before applying the conclusion elsewhere.

[Package overview](/packages/github-actions/) · [Parameter reference](/packages/github-actions/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.23.0/packages/github-actions/tests)
