---
title: Worked example — Review a native Port scorecard
description: Trace an independently assessed Port rule to a missing description in the fixture.
sidebar:
  label: Worked example
  order: 3
---

An Acme platform steward wants to know whether someone who fails a native Port scorecard understands the rule. Install the binaries and get the matching source checkout using the [Port setup guide](/connectors/port/#install-port). From the directory with your mise pins, test the package and generate a report from synthetic Port records.

```sh
portal=seikika-source/packages/port/tests
mise exec -- seikika test "$portal"
mise exec -- seikika report "$portal" --fixtures -o html --out report.html
```

If you built from source, run these commands from the checkout root with the binaries on your `PATH`.

```sh
seikika test packages/port/tests
seikika report packages/port/tests --fixtures -o html --out report.html
```

The 0.10.0 fixture prints `8 passed, 0 failed`. On the report overview, select **Readiness** under **Port scorecard**. The entity ID is `portscorecard:acme/service/readiness`. In **Port scorecard implementation**, the score reaches bronze. **Rules have descriptions** fails because the sole rule has no description.

![The readiness scorecard’s rule outcome fails and asks for each rule’s obligation and supporting evidence.](/packages/screens/port.png)

In a live installation, edit the native rule in Port and run a fresh Seikika report. The same standard will check the updated description.

[Package overview](/packages/port/) · [Parameter reference](/packages/port/reference/)
