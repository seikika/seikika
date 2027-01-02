---
title: Worked example — Review a native Port scorecard
description: Trace an independently assessed Port rule to a missing description in the fixture.
sidebar:
  label: Worked example
  order: 3
---

You’ve failed a scorecard in Port. Can you tell what the rule expects you to change?

Build Seikika from the checkout that includes the Port package. Run these commands from the checkout root to test the package and build a report from synthetic Port records.

```sh
seikika test packages/port/tests
seikika report packages/port/tests --fixtures -o html --out report.html
```

Check that the missing description test passes. Open the report and select `portscorecard:acme/service/readiness`. In **Port scorecard implementation**, the score reaches bronze. **Rules have descriptions** fails because the sole rule has no description.

![The readiness scorecard’s rule outcome fails and asks for each rule’s obligation and supporting evidence.](/packages/screens/port.png)

In a live installation, edit the native rule in Port and run a fresh Seikika report. The same standard will check the updated description.

[Package overview](/packages/port/) · [Parameter reference](/packages/port/reference/)
