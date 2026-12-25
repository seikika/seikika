---
title: Worked example — See where a language is written
description: "A platform engineer checks which code units contain TypeScript before an upgrade."
sidebar:
  label: Worked example
  order: 3
---

A platform engineer is about to upgrade the TypeScript compiler. Before planning the work, they want to know which services contain TypeScript and which are mostly written in it. The operator includes the languages package with services, libraries, docs and the whole repository as units.

## Replay the fixture

[Install Seikika 0.17.0](/start/versions/#build-a-tagged-example) and run these commands from the root of a clone of the [v0.17.0 source](https://github.com/seikika/seikika/tree/v0.17.0). The first command checks the fixture assertions. The second builds a report from the same records, which are the tokei connector’s output for a small sample monorepo.

```sh
seikika test packages/languages/tests
seikika report packages/languages/tests --fixtures -o html --out report.html
```

Check that the test for code units and their languages passes.

## Inspect the result

Open the generated report in a browser and find `language:typescript` in the catalog. Under **How does it relate to the rest?**, **Code units written in it** lists the repository and the web service, and **Code units mostly in it** lists the web service alone.

![TypeScript's related entities: written in code-unit:repository/. and code-unit:service/services/web, mostly in code-unit:service/services/web.](/packages/screens/languages.png)

Only one service needs the upgrade. Open the web service’s code unit to see TypeScript’s 57.1% share of its code before you plan the work with its owner.

[Package overview](/packages/languages/) · [Parameter reference](/packages/languages/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.17.0/packages/languages/tests)
