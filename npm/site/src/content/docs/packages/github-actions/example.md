---
title: Worked example — Investigate a red default branch
description: "A CI owner is deciding whether an unstable default branch needs attention before another merge."
sidebar:
  label: Worked example
  order: 3
---

A CI owner is deciding whether an unstable default branch needs attention before another merge. They inspect a bounded window of runs on main.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/github-actions/tests
seikika report packages/github-actions/tests --fixtures -o html --out github-actions-report.html
```

## Inspect the result

Open the generated report in a browser and find `workflow:.github/workflows/ci.yml` in the catalog. The fixture reports 11 consecutive failures. Of the last 12 decided runs, 92% failed on their first attempt. The evidence includes links to failed runs.

![The reliability rule records eleven failed runs in a row on main.](/packages/screens/github-actions.png)

Use the linked runs to investigate a shared failure before tuning the threshold. Check the branch and observation window before applying the conclusion elsewhere.

[Package overview](/packages/github-actions/) · [Parameter reference](/packages/github-actions/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/github-actions/tests)
