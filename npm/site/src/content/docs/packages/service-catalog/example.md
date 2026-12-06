---
title: Worked example — Check the schedule for a batch environment
description: "An on-call engineer needs to know whether a batch Worker has a configured trigger."
sidebar:
  label: Worked example
  order: 3
---

An on-call engineer needs to know whether a batch Worker has a configured trigger. The operator maps the checked-in environment to its Cloudflare Worker and Grafana identity.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/service-catalog/tests
seikika report packages/service-catalog/tests --fixtures -o html --out service-catalog-report.html
```

## Inspect the result

Open the generated report in a browser and find `service:checkout` in the catalog. The batch environment reports a successful schedule read with no configured triggers. A Grafana metric is present even though its dashboard link is missing.

![The batch Worker’s timestamped schedule read returned no configured triggers.](/packages/screens/service-catalog.png)

Compare the observed schedule with the intended cadence and check its timestamp. Check invocation history separately if the incident concerns whether a job ran.

[Package overview](/packages/service-catalog/) · [Parameter reference](/packages/service-catalog/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/service-catalog/tests)
