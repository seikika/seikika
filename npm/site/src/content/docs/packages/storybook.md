---
title: Storybook standards
description: Check Storybook configuration, stories, accessibility settings, and CI wiring.
sidebar:
  label: Overview
  order: 1
---

Use `storybook` to check Storybook projects for stories, configuration, accessibility tooling, and build or test steps in continuous integration (CI).

## Add the Storybook checks

This example uses the [0.16.0 CLI and connectors](/start/versions/#build-a-tagged-example). For newer packages, see [checkout changes](/start/versions/#upgrade-checkout-packages). You need the CLI and the [Workspace connector](/connectors/workspace/). Add this snippet to your portal's manifest. If you already have a connector named `workspace`, add the glob and record kind to it. Narrow the glob if you want to score only some projects. [Pin and install a package](/packages/#pin-and-install)

```yaml
include:
  - package: github:seikika/seikika/packages/storybook@v0.16.0
connectors:
  - name: workspace
    package: builtin:workspace
    runtime: in-image
    config:
      crates: false
      storybooks: ["**/.storybook/main.*"]
    records: [storybook]
```

The scorecard checks for the accessibility addon by default. Set `requireA11yAddon: false` under `with` if your project applies an accessibility check another way.

## Verify the setup

From the checkout root, run `seikika report .seikika --all` and look for the `storybook-catalog` scorecard. Open one project and confirm that its config path and story count match the checkout. If the project is absent, check the `storybooks` glob. These checks read source files and CI definitions. Run your Storybook build and story tests in CI to verify the project itself. [Scorecard reference](https://github.com/seikika/seikika/blob/v0.16.0/packages/storybook/README.md) · [Test portal](https://github.com/seikika/seikika/tree/v0.16.0/packages/storybook/tests)
