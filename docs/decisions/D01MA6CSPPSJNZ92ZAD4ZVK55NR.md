---
id: D01MA6CSPPSJNZ92ZAD4ZVK55NR
decided: 2026-12-19
---

# Make operator guidance optional and route by task

## Context and Problem Statement

**Owner** Seikika maintainers. This supersedes [D94](D01M7X1Y5T00000000000000000.md).

## Decision Outcome

Keep the CLI and ordinary docs sufficient for operating a portal. Offer a
single optional operator skill for decisions that span commands. Retire
the command-mention scorecard and its ended campaign. Check command
discovery through the installed help tree in CI.

## Pros and Cons of the Options

**Alternatives and evidence** In the [pilot](../../experiments/skill-routing/README.md)
all three approaches completed both assignments. Command skills consumed
the largest discovery catalog. Removing all guidance would also remove the
optional handoff for evidence and approval decisions. Keep the MCP bridge,
the consumer workflow and local standards skills independently selectable.

## More Information

**Reopen** when a reproducible operator failure survives a CLI or documentation
repair, when a harness cannot load the guides, or when a controlled trial
shows a specialized skill improves outcomes. See the [design](../design/cli-skills.md).
