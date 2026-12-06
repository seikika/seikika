---
title: Worked example — Check whether CI can enforce story accessibility
description: "A design-system maintainer wants CI to reject accessibility violations."
sidebar:
  label: Worked example
  order: 3
---

A design-system maintainer wants CI to reject accessibility violations. They first check whether the app has the Storybook configuration and test wiring the policy depends on.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/storybook/tests
seikika report packages/storybook/tests --fixtures -o html --out storybook-report.html
```

## Inspect the result

Open the generated report in a browser and find `storybook:apps/legacy` in the catalog. The legacy app fails the accessibility addon and CI story-test rules. The mobile app reaches gold on the same fixture criteria.

![The legacy app fails the Storybook configuration check.](/packages/screens/storybook.png)

Add the missing configuration and CI execution, then run the actual stories and inspect the accessibility results.

[Package overview](/packages/storybook/) · [Parameter reference](/packages/storybook/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/storybook/tests)
