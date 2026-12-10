---
title: Worked example — See where a language is written
description: "A platform engineer checks which code units contain TypeScript before an upgrade."
sidebar:
  label: Worked example
  order: 3
---

A platform engineer is about to upgrade the TypeScript compiler. Before planning the work, they want to know which services contain TypeScript and which are mostly written in it. The operator includes the languages package with services, libraries, docs and the whole repository as units.

## Replay the fixture

[Install Seikika](/start/install/) 0.10.0 and run these commands from the root of a clone of the [v0.10.0 source](https://github.com/seikika/seikika/tree/v0.10.0). The first command checks the fixture assertions. The second builds a report from the same records, which are the tokei connector’s output for a small sample monorepo.

```sh
seikika test packages/languages/tests
seikika report packages/languages/tests --fixtures -o html --out report.html
```

The test prints `11 passed, 0 failed`.

## Inspect the result

Open the generated report and select **Catalog → Language → TypeScript**. Under **How does it relate to the rest?**, the incoming **Languages** links list the two code units with TypeScript files, `sample` and `web`. Follow **web** in this group. Check the ID `code-unit:service/services/web` on the page. The **Primary language** group also includes units from file resolution, so more than one link there is named **web**.

![Incoming Languages links for the repository and web service on the fixture’s TypeScript page.](/packages/screens/languages.png)

The web service has seven lines of code. TypeScript accounts for four of them (57.1%). The other language is TSX. Of the services in this fixture, only the web service contains TypeScript. Its owner can use that scope to plan the upgrade.

[Package overview](/packages/languages/) · [Parameter reference](/packages/languages/reference/) · [Fixture and assertions](https://github.com/seikika/seikika/tree/v0.10.0/packages/languages/tests)
