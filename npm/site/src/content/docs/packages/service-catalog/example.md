---
title: Worked example — Check the schedule for a batch environment
description: "An on-call engineer needs to know whether a batch Worker has a configured trigger."
sidebar:
  label: Worked example
  order: 3
---

When should the batch Worker run? Start by checking whether it has a trigger at all. The example maps the environment declared in Git to its Cloudflare Worker and Grafana identity.

## Replay the fixture

[Install Seikika 0.23.0](/start/versions/#build-a-tagged-example) and check out the [v0.23.0 source](https://github.com/seikika/seikika/tree/v0.23.0). From the repository root, test the fixture and build a report from the same records.

```sh
seikika test packages/service-catalog/tests
seikika report packages/service-catalog/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `service:checkout` in the catalog. The batch environment reports a successful schedule read with no configured triggers. A Grafana metric is present even though its dashboard link is missing.

![The batch Worker’s timestamped schedule read returned no configured triggers.](/packages/screens/service-catalog.png)

Compare the observed schedule with the intended cadence and check its timestamp. Check invocation history separately if the incident concerns whether a job ran.

[Package overview](/packages/service-catalog/) · [Parameter reference](/packages/service-catalog/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.23.0/packages/service-catalog/tests)
