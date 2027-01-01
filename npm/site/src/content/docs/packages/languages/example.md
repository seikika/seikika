---
title: Worked example — See where a language is written
description: "A platform engineer checks which code units contain TypeScript before an upgrade."
sidebar:
  label: Worked example
  order: 3
---

Which services will need attention when you upgrade the TypeScript compiler? Start with every service that contains TypeScript, then see which ones use it for most of their code.

The example counts services, libraries, docs and the whole repository as separate units.

## Replay the fixture

[Install Seikika 0.22.0](/start/versions/#build-a-tagged-example) and check out the [v0.22.0 source](https://github.com/seikika/seikika/tree/v0.22.0). From the repository root, test the fixture and build a report from the same records, which are the tokei connector’s output for a small sample monorepo.

```sh
seikika test packages/languages/tests
seikika report packages/languages/tests --fixtures -o html --out report.html
```

Check that the test for code units and their languages passes.

## Inspect the result

Open the generated report in a browser and find `language:typescript` in the catalog. Under **How does it relate to the rest?**, **Mostly written in it** lists two units: `web`, the service at `services/web`, and `sample`, the whole repository.

![TypeScript's related entities: mostly written in it are web and sample.](/packages/screens/languages.png)

Only one service needs the upgrade. Open `web` to see that TypeScript is its primary language and TSX its other one before you plan the work with its owner.

[Package overview](/packages/languages/) · [Parameter reference](/packages/languages/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.22.0/packages/languages/tests)
