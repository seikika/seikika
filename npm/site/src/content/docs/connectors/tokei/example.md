---
title: Worked example — Find which services a TypeScript upgrade touches
description: "A platform engineer scopes a TypeScript compiler upgrade across a monorepo."
sidebar:
  label: Worked example
  order: 3
---

A platform engineer plans a TypeScript compiler upgrade in a monorepo with Rust, Python and TypeScript services. Which services need the upgrade, and is TypeScript their main language or a few scripts?

## What the operator connects

The operator includes the [languages package](/packages/languages/) and names the directories that matter as units, each group after the ecosystem of the projects in it: `services/api` is a `cargo` crate, `services/web` an `npm` package, `libs/*` `python` libraries and `.` the whole repository. The counts land on the units Seikika finds from each project's manifest. Vendored code and test fixtures are excluded. [Configuration reference](/connectors/tokei/reference/)

## Read the result

From a Seikika source checkout, replay the package’s fixture. The fixture is the connector’s own output for a small sample monorepo, so the replay needs no checkout of that sample. Open the generated HTML file in your browser. [Install Seikika](/start/install/)

```sh
seikika report packages/languages/tests --fixtures -o html --out languages-report.html
```

Open **Catalog → Language → TypeScript**. Under **How does it relate to the rest?**, **Mostly written in it** lists two units: `web`, the service at `services/web`, and `sample`, the whole repository. Follow `web`.

![The web service's unit: npm ecosystem, directory services/web, 4 files, written in TypeScript (primary) and TSX.](/connectors/screens/tokei.png)

The web service is an npm unit with 4 files, mostly TypeScript, and its other language is TSX. Under **Every field**, **Lines, counted by tokei: Code lines** shows 7. The API service and the shared library don’t appear, so the upgrade touches one service. Plan it with the web service’s owner. If a unit listed TypeScript without being mostly written in it, check whether those files are build scripts before you include the unit.

[Fixture and assertions](https://github.com/seikika/seikika/tree/main/packages/languages/tests) · [tokei](https://github.com/XAMPPRocky/tokei) · [Connector overview](/connectors/tokei/)
