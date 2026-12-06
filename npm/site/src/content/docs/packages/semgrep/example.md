---
title: Worked example — Review suppressed uses of a restricted API
description: "A platform team has a Semgrep rule for a restricted ORM call."
sidebar:
  label: Worked example
  order: 3
---

A platform team has a Semgrep rule for a restricted ORM call. A reviewer needs to see both the remaining call and the exceptions that developers have added.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/semgrep/tests
seikika report packages/semgrep/tests --fixtures -o html --out semgrep-report.html
```

## Inspect the result

Open the generated report in a browser and find `no-orm:app/a.py` in the catalog. The report counts three findings in app/a.py. Lines 1 and 3 are marked suppressed. Line 4 is active.

![The finding list labels two suppressions and one active match.](/packages/screens/semgrep.png)

Inspect the active call and request either a repair or a justified exception. Review the two existing annotations before accepting the remaining debt.

[Package overview](/packages/semgrep/) · [Parameter reference](/packages/semgrep/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/semgrep/tests)
