---
title: Worked example — Hold a promotion for missing preview evidence
description: "A release reviewer must decide whether a stack is ready for a promotion that requires silver."
sidebar:
  label: Worked example
  order: 3
---

A release reviewer must decide whether a stack is ready for a promotion that requires silver. Its release controls and resource policy both have observations.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/infrastructure/tests
seikika report packages/infrastructure/tests --fixtures -o html --out infrastructure-report.html
```

## Inspect the result

Open the generated report in a browser and find `stack:partial` in the catalog. The partial stack reaches bronze. The preview is unknown, policy passes and change-evidence fails. The fixture isolates the missing preview from the controls already measured.

![The preview rule has no observation for the partial stack.](/packages/screens/infrastructure.png)

Obtain a native preview for the enrolled target and revision, record the receipt and reassess the promotion.

[Package overview](/packages/infrastructure/) · [Parameter reference](/packages/infrastructure/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/infrastructure/tests)
