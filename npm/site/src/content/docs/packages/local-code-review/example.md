---
title: Worked example — Check the review attached to a commit
description: "A maintainer has received a commit and wants evidence that its final diff was reviewed."
sidebar:
  label: Worked example
  order: 3
---

A maintainer has received a commit and wants evidence that its final diff was reviewed. The test portal consumes the recorded review result as a commit record.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/local-code-review/tests
seikika report packages/local-code-review/tests --fixtures -o html --out local-code-review-report.html
```

## Inspect the result

Open the generated report in a browser and find `commit:missing` in the catalog. The missing example fails reviewed-before-commit. The reviewed commit passes the same rule. The fixture replays recorded evidence without invoking a model.

![The commit’s review check fails with missing evidence.](/packages/screens/local-code-review.png)

Inspect the trailer against the commit trees. If it is missing or stale, review the staged candidate before attaching a fresh attestation.

[Package overview](/packages/local-code-review/) · [Parameter reference](/packages/local-code-review/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/local-code-review/tests)
