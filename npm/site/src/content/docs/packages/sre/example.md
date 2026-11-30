---
title: Worked example — Investigate a burn after a readiness review
description: "A service owner sees a burning checkout objective and wants to know whether the readiness review missed a requirement."
sidebar:
  label: Worked example
  order: 3
---

A service owner sees a burning checkout objective and wants to know whether the readiness review missed a requirement. The portal tracks readiness and observed health separately.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/sre/tests
seikika report packages/sre/tests --fixtures -o html --out sre-report.html
```

## Inspect the result

Open the generated report in a browser and find `sre-readiness:checkout@production` in the catalog. Checkout in production earns bronze for readiness. The health entity in the same fixture reports burning with a burn rate of 15 at its recorded observation time.

![The checkout readiness scorecard reaches bronze in the fixture.](/packages/screens/sre.png)

Use the readiness results to review preparation. For the incident, refresh the live health source and follow the service’s burn-rate playbook.

[Package overview](/packages/sre/) · [Parameter reference](/packages/sre/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/sre/tests)
