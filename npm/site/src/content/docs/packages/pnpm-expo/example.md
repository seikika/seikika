---
title: Worked example — Resolve conflicting EAS configuration
description: "A mobile maintainer is deciding which build configuration to keep in a monorepo."
sidebar:
  label: Worked example
  order: 3
---

A mobile maintainer is deciding which build configuration to keep in a monorepo. The operator has selected the Expo app locations in the workspace connector.

## Replay the fixture

Use a CLI built from the [fixture revision](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf). Run from the root of that checkout. The first command checks the fixture assertions. The second builds a report from the same records.

```sh
seikika test packages/pnpm-expo/tests
seikika report packages/pnpm-expo/tests --fixtures -o html --out pnpm-expo-report.html
```

## Inspect the result

Open the generated report in a browser and find `expo-app:apps/legacy` in the catalog. The legacy app fails single-canonical-eas. Its evidence names both the root eas.json and apps/legacy/eas.json. The healthy mobile app reaches gold.

![The rule lists the two competing eas.json paths.](/packages/screens/pnpm-expo.png)

Choose the intended configuration with the app owner, remove the competing source and rerun the workspace checks.

[Package overview](/packages/pnpm-expo/) · [Parameter reference](/packages/pnpm-expo/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/7985dbcf91a04a31b064322cb2a1b6cb4ea5f8cf/packages/pnpm-expo/tests)
