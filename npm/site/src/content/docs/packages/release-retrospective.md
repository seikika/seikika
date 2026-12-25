---
title: Release retrospectives
description: Identify each release that needs a retrospective and review its delivery evidence.
sidebar:
  label: Overview
  order: 1
---

Give every authorized release an owner, a deadline and a retrospective. Include failed and partial releases. Keep the list of expected attempts in the system that authorizes releases so a missing retrospective still shows up in the audit.

[Install Seikika 0.17.0](/start/versions/#build-a-tagged-example). Copy the package directory from the [v0.17.0 source](https://github.com/seikika/seikika/tree/v0.17.0/packages/release-retrospective) to `packages/release-retrospective` in your repository. Include it in a portal, and set the command that reads your release observations from the repository root.

```yaml
include:
  - package: ../packages/release-retrospective
    with:
      expectedInventory: roster.json
      evidenceCommand: [cat, evidence/releases.ndjson]
```

Use the report's expected-inventory check to catch a missing release observation. Run the audit lifecycle plan to see which judgments each release still needs.

```sh
seikika lifecycle plan --portal .seikika --at audit
seikika assess brief release:demo/12 --portal .seikika
```

A reviewer records what needed intervention, what should change and what happened to the previous improvement. Save the dated assessment at the path in the brief. Poor delivery can still earn a passing retrospective when the reviewer explains what happened and why.
