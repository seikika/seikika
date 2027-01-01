---
title: Worked example — Check the review attached to a commit
description: "A maintainer has received a commit and wants evidence that its final diff was reviewed."
sidebar:
  label: Worked example
  order: 3
---

A maintainer ran Open Code Review before committing. Did the review cover the changes that actually made it into the commit? Compare the recorded review with the final diff.

## Replay the fixture

[Install Seikika 0.22.0](/start/versions/#build-a-tagged-example) and check out the [v0.22.0 source](https://github.com/seikika/seikika/tree/v0.22.0). From the repository root, test the fixture and build a report from the same records.

```sh
seikika test packages/local-code-review/tests
seikika report packages/local-code-review/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `commit:missing` in the catalog. The missing example fails reviewed-before-commit. The reviewed commit passes the same rule. The fixture replays recorded evidence without invoking a model.

![The commit’s review check fails with missing evidence.](/packages/screens/local-code-review.png)

Inspect the trailer against the commit trees. If it is missing or stale, review the staged candidate before attaching a fresh attestation.

[Package overview](/packages/local-code-review/) · [Parameter reference](/packages/local-code-review/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.22.0/packages/local-code-review/tests)
