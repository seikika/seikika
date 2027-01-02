---
title: pnpm and Expo
description: Check a pnpm workspace and its Expo apps for reproducible toolchain and build settings.
sidebar:
  label: Overview
  order: 1
---

Check whether the monorepo and continuous integration (CI) agree on how to install and build your Expo apps. The package reads workspace files and workflows to check the package manager pin, lockfile, linker and Expo settings.

## Add the workspace checks

Install [Seikika 0.23.0](/start/versions/#build-a-tagged-example), `seikika-facts`, the [Runner connector](/connectors/runner/) and Node.js 22 or later. Set `apps` to the Expo app glob for your layout. [Pin and install a package](/packages/#pin-and-install)

```yaml
include:
  - package: github:seikika/seikika/packages/pnpm-expo@v0.23.0
    with:
      apps: "apps/*/app.json"
```

Set `requireHoisted: true` under the include's `with` settings if your repository requires a hoisted setup. In that setup, pnpm places dependencies in shared `node_modules` locations.

## Verify the workspace and apps

From the checkout root, run `seikika report .seikika --all`. Look for `pnpm-workspace` on the workspace and `expo-app` on each matching app. If an app is missing, compare its config path with the `apps` glob. The package checks whether CI pins Expo Doctor. Run Expo Doctor in your app's CI for the live checks. [Parameter reference](/packages/pnpm-expo/reference/) · [Test portal](https://github.com/seikika/seikika/tree/v0.23.0/packages/pnpm-expo/tests)
