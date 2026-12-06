---
title: Worked example — Reopen a review after a rubric change
description: "A standards steward wants to know which saved verdicts can still inform adoption after a rubric edit."
sidebar:
  label: Worked example
  order: 3
---

A standards steward wants to know which saved verdicts can still inform adoption after a rubric edit.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/meta-scoring/tests
seikika report packages/meta-scoring/tests --fixtures -o html --out meta-scoring-report.html
```

## Inspect the result

Open the generated report in a browser and find `scorecard:meta-package-test/stale-rubric` in the catalog. The stale-rubric scorecard fails the assessed rule. The fixture checks that its review state is stale, while a clean assessment of the current definition and rubric reaches gold.

![The assessed rule fails for the scorecard with an out-of-date review.](/packages/screens/meta-scoring.png)

Compare the assessment and scorecard records. The subject hashes match, but the recorded rubric hash differs from the current one. Repeat the review against the current rubric before relying on its verdict.

[Package overview](/packages/meta-scoring/) · [Parameter reference](/packages/meta-scoring/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/meta-scoring/tests)
