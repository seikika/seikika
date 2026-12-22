---
title: Worked example — Review suppressed uses of a restricted API
description: "A platform team has a Semgrep rule for a restricted ORM call."
sidebar:
  label: Worked example
  order: 3
---

A platform team has a Semgrep rule for a restricted ORM call. A reviewer needs to see both the remaining call and the exceptions that developers have added.

## Replay the fixture

[Install Seikika 0.16.0](/start/versions/#build-a-tagged-example) and run these commands from the root of a clone of the [v0.16.0 source](https://github.com/seikika/seikika/tree/v0.16.0). The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/semgrep/tests
seikika report packages/semgrep/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `no-orm:app/a.py` in the catalog. The report counts three findings in app/a.py. Lines 1 and 3 are marked suppressed. Line 4 is active.

![The finding list labels two suppressions and one active match.](/packages/screens/semgrep.png)

Inspect the active call and request either a repair or a justified exception. Review the two existing annotations before accepting the remaining debt.

[Package overview](/packages/semgrep/) · [Parameter reference](/packages/semgrep/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.16.0/packages/semgrep/tests)
