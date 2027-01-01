---
title: Seikika and the linter/formatter ecosystem
description: Use results from linters and formatters in Seikika scorecards.
sidebar:
  order: 9
relationship: complement
peer: Linters and formatters
last_verified: 2026-11-26
claim_sources:
  - https://github.com/seikika/seikika/blob/main/docs/design/seikika-and-tools.md
---

Keep running ESLint, Ruff or rustfmt with the configuration your team already trusts. If a developer can reproduce and fix a finding locally, preserve that route.

Consider Seikika when you need to combine findings from several tools or compare the next change against a shared baseline.

1. Configure the rules in each tool's own configuration file.
2. Pin the tool version in your Seikika portal. Run `seikika doctor` to check that it is installed.
3. Choose a package that understands the tool's output. For example, the [SARIF package](/packages/sarif/) reads Static Analysis Results Interchange Format, a common format for linter findings.
4. Check the [scorecard results](/concepts/scorecards/) for evidence. Run the tool on its own when you need its original output or a code fix.

Use [Gate pull requests](/operators/ci/) to apply a baseline after the tool runs reliably. See [the tool integration design](https://github.com/seikika/seikika/blob/main/docs/design/seikika-and-tools.md) for when to add a mapping or connector.

## Trace one finding from tool to review

Start with one reproducible lint finding. Compare its rule ID, file and line in native output and in the portal. If the team only needs a formatter to change the file, run the formatter directly. A shared baseline helps when the team needs to tell new findings from accepted debt. See the [worked example with Ruff](/packages/sarif/example/).
