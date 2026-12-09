# Seikika operator plugin

Equip a coding agent to build, test, and operate a Seikika portal. This
[Agent Plugins 1.0.0](https://github.com/agentplugins/agent-plugins-spec) package
contains operator skills and a stdio MCP bridge to a running portal. [Project charter](https://seikika.com/philosophy/)

- [Install with the Skills CLI, APM, Claude Code or Cursor](https://seikika.com/agents/operator-plugin/).
- [Onboard an agent to follow repository standards](https://seikika.com/agents/repository-workflow/).
- [Configure an MCP connection](https://seikika.com/agents/reads/).

In Claude Code 2.1.275 or later, use this command from a session:

```text
/plugin install seikika-operator --marketplace seikika/seikika
```

The portable and native manifests share the same `skills/` directory and
`mcp.json`. Install the Seikika CLI separately. Use the CLI version pinned by
your portal checkout, and start the portal before you connect to its tools.

## Validate a change

Validate the portable manifests against the vendored Agent Plugins 1.0.0
schemas and each skill with `skills-ref validate`. Verify a project install
from the repository marketplace with Claude Code and use Cursor's local
plugin import for a consumer check. Keep the three plugin manifest versions
in sync with Seikika. [Agent plugin design](../../docs/design/agent-plugins.md)
