# seikika-operator agent plugin

An [Agent Plugins 1.0.0](https://github.com/agentplugins/agent-plugins-spec) package for Seikika
operators and their coding agents. Use the [project charter](https://seikika.com/philosophy/) to connect a portal change to the software outcome it protects. For a new adoption, [audit a repository](https://seikika.com/start/quickstart/#audit-your-repository) before choosing a package or gate.

The plugin contains:
- [Agent Skills](https://github.com/agentskills/agentskills) for authoring, testing, planning and
  operating a portal, including one skill per `seikika` command (D94)
- a prototype MCP launcher. To connect with a released CLI, point `seikika mcp --url PORTAL_URL` at a running portal. [Connect an agent](https://seikika.com/reference/mcp/)

**Status:** pre-release skeleton. The plugin is MIT-licensed, like the project (D88). Each `seikika`
command has a skill under `skills/<slug>/` that names the invocation (D94).

Design: [docs/design/agent-plugins.md](../../docs/design/agent-plugins.md).

**Validation** (done before each commit):
- `plugin.json` and `mcp.json` validate against the official 1.0.0 JSON schemas.
- Every skill passes `skills-ref validate`.
