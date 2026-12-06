---
title: Worked example — Find a file missing from a team's lint run
description: Replay the web team's coverage report to identify the file that its lint run missed.
sidebar:
  label: Worked example
  order: 3
---

The web team requires linting for two files. Its Trunk run recorded an ESLint evaluation for one. Use the package fixture to find the missing file and see why the coverage rule failed.

## Replay the fixture

From the root of the [source checkout](https://github.com/seikika/seikika/tree/305e05a85a35e3ebef1b4312a2ff061b72fb9b5f), run the fixture assertions and generate a self-contained report.

```sh
seikika test packages/capability-coverage/tests
seikika report packages/capability-coverage/tests --fixtures -o html --out team-coverage.html
```

## Inspect the result

Open `team-coverage.html` and select `coverage:web/lint` in the catalog. Under **Team capability coverage**, expand **Every required file was evaluated**. The evidence shows `1/2 evaluated`, names `trunk / eslint (1)` as the contributor, and identifies `ui.js` as missing.

![The web team's coverage rule shows one of two files evaluated through Trunk and ESLint, with ui.js missing.](/packages/screens/capability-coverage.png)

For a live run, inspect the runner’s file selection and exclusions for `ui.js`. Rerun the check and collect fresh evidence for the same commit. When both required files have completed evaluations, the team earns the **covered** level.

[Package overview](/packages/capability-coverage/) · [Parameter reference](/packages/capability-coverage/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/305e05a85a35e3ebef1b4312a2ff061b72fb9b5f/packages/capability-coverage/tests)
