---
title: Worked example — Hold a promotion for missing preview evidence
description: "A release reviewer must decide whether a stack is ready for a promotion that requires silver."
sidebar:
  label: Worked example
  order: 3
---

A release reviewer must decide whether a stack is ready for a promotion that requires silver. Its release controls and resource policy both have observations.

## Replay the fixture

[Install Seikika 0.16.0](/start/versions/#build-a-tagged-example) and run these commands from the root of a clone of the [v0.16.0 source](https://github.com/seikika/seikika/tree/v0.16.0). The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/infrastructure/tests
seikika report packages/infrastructure/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `stack:partial` in the catalog. The partial stack reaches bronze. The preview is unknown, policy passes and change-evidence fails. The fixture isolates the missing preview from the controls already measured.

![The preview rule has no observation for the partial stack.](/packages/screens/infrastructure.png)

Run the native preview for the enrolled target and revision, record the receipt, and review the promotion again.

[Package overview](/packages/infrastructure/) · [Parameter reference](/packages/infrastructure/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.16.0/packages/infrastructure/tests)
