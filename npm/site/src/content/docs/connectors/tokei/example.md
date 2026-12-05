---
title: Worked example — Find which services a TypeScript upgrade touches
description: "A platform engineer scopes a TypeScript compiler upgrade across a monorepo."
sidebar:
  label: Worked example
  order: 3
---

A platform engineer plans a TypeScript compiler upgrade in a monorepo with Rust, Python and TypeScript services. Which services need the upgrade, and is TypeScript their main language or a few scripts?

## What the operator connects

The operator includes the [languages package](/packages/languages/) and names the directories that matter as units: each `services/*` directory is a service, `libs/*` a library, `docs` the documentation and `.` the whole repository. Vendored code and test fixtures are excluded. [Configuration reference](/connectors/tokei/reference/)

## Read the result

From a Seikika source checkout on `main`, build the CLI, then replay the package’s fixture. The fixture is the connector’s own output for a small sample monorepo, so the replay needs no checkout of that sample. Open the generated HTML file in your browser. [Build the CLI](/start/install/#build-from-source)

```sh
cargo build -p seikika-cli -p seikika-connector-tokei
target/debug/seikika report packages/languages/tests --fixtures -o html --out languages-report.html
```

Open **Catalog → Language → typescript**. Under **How does it relate to the rest?**, **Code units mostly in it** lists one service: `code-unit:service/services/web`. Follow it.

![The web service's code unit: 7 code lines in 2 files, primary language typescript at a 57.1% share, 2 languages.](/connectors/screens/tokei.png)

The web service is mostly TypeScript, 57.1% of its code, and its other language is TSX. The API service and the shared library don’t appear, so the upgrade touches one service. Plan it with the web service’s owner. If a unit showed TypeScript at a small share, check whether those files are build scripts before you include the unit.

[Fixture and assertions](https://github.com/seikika/seikika/tree/main/packages/languages/tests) · [tokei](https://github.com/XAMPPRocky/tokei) · [Connector overview](/connectors/tokei/)
