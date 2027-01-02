---
title: Worked example — Resolve conflicting EAS configuration
description: "A mobile maintainer is deciding which build configuration to keep in a monorepo."
sidebar:
  label: Worked example
  order: 3
---

You’ve found more than one build configuration in the monorepo. Before you remove one, check which Expo apps the workspace connector includes.

## Replay the fixture

[Install Seikika 0.23.0](/start/versions/#build-a-tagged-example) and check out the [v0.23.0 source](https://github.com/seikika/seikika/tree/v0.23.0). From the repository root, test the fixture and build a report from the same records.

```sh
seikika test packages/pnpm-expo/tests
seikika report packages/pnpm-expo/tests --fixtures -o html --out report.html
```

## Inspect the result

Open the generated report in a browser and find `expo-app:apps/legacy` in the catalog. The legacy app fails single-canonical-eas. Its evidence lists both the root eas.json and apps/legacy/eas.json. The healthy mobile app reaches gold.

![The rule lists the two competing eas.json paths.](/packages/screens/pnpm-expo.png)

Choose the intended configuration with the app owner, remove the competing source and rerun the workspace checks.

[Package overview](/packages/pnpm-expo/) · [Parameter reference](/packages/pnpm-expo/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.23.0/packages/pnpm-expo/tests)
