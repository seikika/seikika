---
title: Worked example — Investigate a burn after a readiness review
description: "A service owner sees a burning checkout objective and wants to know whether the readiness review missed a requirement."
sidebar:
  label: Worked example
  order: 3
---

Checkout is using up its error budget. Did the team miss something in the readiness review? Compare the review with what the service is doing in production.

## Replay the fixture

[Install Seikika 0.22.0](/start/versions/#build-a-tagged-example) and check out the [v0.22.0 source](https://github.com/seikika/seikika/tree/v0.22.0). From the repository root, test the fixture and build a report from the same records.

```sh
seikika test packages/sre/tests
seikika report packages/sre/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `sre-readiness:checkout@production` in the catalog. Checkout in production earns bronze for readiness. The health entity in the same fixture reports burning with a burn rate of 15 at its recorded observation time.

![The checkout readiness scorecard reaches bronze in the fixture.](/packages/screens/sre.png)

Use the readiness results to review preparation. For the incident, refresh the live health source and follow the service’s burn-rate playbook.

[Package overview](/packages/sre/) · [Parameter reference](/packages/sre/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.22.0/packages/sre/tests)
