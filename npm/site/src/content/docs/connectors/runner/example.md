---
title: Worked example — Reproduce a Ruff finding from the report
description: "Two Ruff findings appear in a file, but the developer has already suppressed one in source."
sidebar:
  label: Worked example
  order: 3
---

Ruff found two issues in the same file. A developer has already suppressed one in the source. Check which finding still counts against the scorecard.

## What the operator connects

The SARIF package configures Runner with a Ruff command, `parse: sarif` and a Python file glob. Its rule compares the active finding count with zero. The package fixture includes clean, messy and suppressed-only files. [Configuration reference](/connectors/runner/reference/)

## Read the result

[Install Seikika](/start/install/) and run this command from the root of the Seikika source checkout. It builds an HTML report from local samples, so you can follow along without a provider account.

```sh
seikika report packages/sarif/tests --fixtures -o html --out runner-report.html
```

Open **Catalog → Python file → messy.py**. Under **No findings**, inspect `line 3: F401`. Under **Fields**, compare `total` (2) with `active` (1). The report also records the Ruff command for this file.

![Reproduce a Ruff finding from the report in the Seikika fixture report for py-lint:app/messy.py](/connectors/screens/runner.png)

A developer with the matching checkout and Ruff version can copy the command, remove the unused `os` import and rerun it. In the fixture, compare `py-lint:app/quiet.py` to see a file with only a suppressed finding reach clean.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/packages/sarif/tests) · [Ruff F401](https://docs.astral.sh/ruff/rules/unused-import/) · [Connector overview](/connectors/runner/)
