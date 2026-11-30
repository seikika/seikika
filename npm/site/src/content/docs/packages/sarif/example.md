---
title: Worked example — Triage a Ruff finding with a suppression policy
description: "A Python maintainer wants to fix an active lint finding while respecting the team’s existing suppressions."
sidebar:
  label: Worked example
  order: 3
---

A Python maintainer wants to fix an active lint finding while respecting the team’s existing suppressions. The operator has configured Runner to ingest Ruff’s SARIF output.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/sarif/tests
seikika report packages/sarif/tests --fixtures -o html --out sarif-report.html
```

## Inspect the result

Open the generated report in a browser and find `py-lint:app/messy.py` in the catalog. The active F401 is the unused os import on line 3 of app/messy.py. The separate suppressed-only file stays clean under the fixture’s default policy.

![The No findings rule points to the unused os import on line 3.](/packages/screens/sarif.png)

Remove the unused import and rerun Ruff with the same scope. Review the suppression policy separately if the team intends to count suppressed results.

[Package overview](/packages/sarif/) · [Parameter reference](/packages/sarif/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/sarif/tests)
