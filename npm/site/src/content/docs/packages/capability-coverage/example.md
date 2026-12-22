---
title: Worked example — Find a file missing from a team's lint run
description: Replay the web team's coverage report to identify the file that its lint run missed.
sidebar:
  label: Worked example
  order: 3
---

The web team requires linting for two files. Its Trunk run recorded an ESLint evaluation for one. Use the package fixture to find the missing file and see why the coverage rule failed.

## Replay the fixture

[Install Seikika 0.16.0](/start/versions/#build-a-tagged-example). From the root of a clone of the [v0.16.0 source](https://github.com/seikika/seikika/tree/v0.16.0), run the fixture assertions and generate a self-contained report.

```sh
seikika test packages/capability-coverage/tests
seikika report packages/capability-coverage/tests --fixtures -o html --out report.html
```

## Inspect the result

Open `report.html` and select `coverage:web/lint` in the catalog. Under **Team capability coverage**, expand **Every required file was evaluated**. The evidence shows `1/2 evaluated`, lists `trunk / eslint (1)` as the contributor, and reports `ui.js` as missing.

![The web team's coverage rule shows one of two files evaluated through Trunk and ESLint, with ui.js missing.](/packages/screens/capability-coverage.png)

For a live run, inspect the runner’s file selection and exclusions for `ui.js`. Rerun the check and collect fresh evidence for the same commit. When both required files have completed evaluations, the team earns the **covered** level.

[Package overview](/packages/capability-coverage/) · [Parameter reference](/packages/capability-coverage/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.16.0/packages/capability-coverage/tests)
