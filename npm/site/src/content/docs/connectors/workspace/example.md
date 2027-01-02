---
title: Worked example — Repair a missing runbook link
description: "An on-call engineer follows the README during a handoff and hits a missing runbook."
sidebar:
  label: Worked example
  order: 3
---

Someone moved the runbook. The person taking over on call finds out when they follow the README. How could the author have caught that during review?

## What the operator connects

The starter’s Workspace connector reads the README and Markdown under `docs/`. The manifest maps `doc.brokenLinks` onto a Doc entity. The docs scorecard requires an empty list and displays the missing paths as evidence. [Configuration reference](/connectors/workspace/reference/)

## Read the result

[Install Seikika](/start/install/) and run this command from the root of the Seikika source checkout. It builds an HTML report from local samples, so you can follow along without a provider account.

```sh
seikika report examples/repo-portal-starter --fixtures -o html --out workspace-report.html
```

Open **Catalog → Doc** and choose the entry whose ID is `doc:README.md`. Under **Docs with working links**, the **Links resolve** rule fails and lists `docs/runbook.md`. Compare it with `doc:docs/overview.md`, whose links resolve.

![Repair a missing runbook link in the Seikika fixture report for doc:README.md](/connectors/screens/workspace.png)

In the actual checkout, restore the runbook or correct the README link. Run the report against that checkout with Workspace on the path and omit `--fixtures` to collect the edited files. The broken path disappears after the link resolves.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/repo-portal-starter) · [Workspace settings for document globs](/connectors/workspace/reference/#settings) · [Connector overview](/connectors/workspace/)
