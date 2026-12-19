# Discover commands and choose operator guidance

**Status** Implemented by [the routing decision](../decisions/D01MA6CSPPSJNZ92ZAD4ZVK55NR.md), which supersedes [D94](../decisions/D01M7X1Y5T00000000000000000.md).

Start with `seikika --help` and follow a command group to its leaves. For
example, `seikika assess --help` lists the review operations and
`seikika assess check --help` describes one operation. Tools can read the
command inventory with `seikika describe`.

The [operator plugin](../../plugins/seikika-operator/README.md) offers one
optional entry point. Read the build guide when adopting or writing a
standard. Use the review guide to investigate or assess a result. Action
previews and authorization boundaries are in the entry point itself.

## Verification

Run `mise run check:operator-skill` after building the CLI. The check starts
from the advertised inventory, follows the parent help for each command and
opens its usage. It also verifies the packaged entry point and its local
guides. The [skill standard](skill-standards.md) still checks structure and
the [consumer pilot](../../experiments/skill-routing/README.md) records
observed tasks. Neither a help listing nor a passing fixture establishes
that an agent will choose the right task.

## Adding guidance

Keep flags in the CLI and examples in their owning guide. When a real task
fails, preserve the failure and a working control. Try an executable check
first. Add instructions for remaining decisions and compare with ordinary
documentation in a fresh session. Keep the application repository workflow
and repository-specific skills separate from the operator plugin.

## Sources

- [Command definitions](../../crates/seikika-cli/src/main.rs)
- [CLI discovery check](../../scripts/check-operator-skill.py)
- [Assignments, observations and limitations](../../experiments/skill-routing/README.md)
