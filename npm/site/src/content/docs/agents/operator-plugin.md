---
title: Install the operator plugin
description: Install Seikika's optional operator skill and connect an agent to a running portal.
sidebar:
  order: 2
---

Run `seikika --help` to see what you can do with the CLI alone. For help adopting a standard, reviewing evidence or previewing an action, install the optional `seikika` skill and read the [operator guide](/operators/standards/).

If you're changing application code under an existing policy, use the [repository workflow skill](/agents/repository-workflow/).

## Upgrade from command skills

In versions through 0.15.0, the plugin shipped individual command skills. If you selected skills by name, replace those selections with `seikika` when updating to a revision with the router. Remove superseded copies through the installer that owns them, update its lockfile and start a new session. Check that the operator plugin lists one skill. Keep locally generated skills. If a project depends on a previous procedure, stay on its reviewed revision while migrating.

## Install with the Skills CLI

From the project root, install the router for Codex or Cursor.

```sh
repo=https://github.com/seikika/seikika
operator_source=$repo/tree/main/plugins/seikika-operator
npx skills add "$operator_source" --skill seikika -a codex cursor -y
```

For shared projects, use a reviewed tag or commit in place of `main` and commit `skills-lock.json`. Recreate the installation with `npx skills install --frozen-lockfile`. This installer provides the skill files. To connect a server, use the [MCP setup guide](/agents/reads/#connect-a-client). [Skills CLI reference](https://github.com/vercel-labs/skills/blob/main/docs/commands.md)

## Install with APM

Install [Microsoft Agent Package Manager](https://microsoft.github.io/apm/getting-started/installation/) and run this from your project root. APM installs the portable plugin as a unit for GitHub Copilot.

```sh
apm install seikika/seikika/plugins/seikika-operator --target copilot
```

For other targets, use APM to install the router directory. For a complete Claude Code or Cursor plugin with the MCP bridge, use the marketplace steps below.

```sh
pkg=seikika/seikika/plugins/seikika-operator/skills
apm install "$pkg/seikika" --target claude,cursor
```

Review the deployed files and commit `apm.yml` and `apm.lock.yaml`. Add `#TAG` or `#COMMIT` to a source to select a reviewed revision. Restore with `apm install --frozen`. [APM reproducible installs](https://microsoft.github.io/apm/consumer/run-in-ci/)

## Install from a marketplace

In Claude Code, add Seikika's Git marketplace and install the operator plugin for the current project.

```sh
claude plugin marketplace add seikika/seikika
claude plugin install seikika-operator@seikika --scope project
```

In Cursor on a team with marketplace imports enabled, open **Dashboard → Plugins & MCPs → Team marketplaces**. Import `https://github.com/seikika/seikika` and select **Seikika Operator** in **Customize**. For a local trial, copy the `plugins/seikika-operator` directory from a reviewed checkout into `~/.cursor/plugins/local/` and reload the editor. These are the repository and team marketplace paths. [Claude Code marketplaces](https://code.claude.com/docs/en/plugin-marketplaces) · [Cursor plugin and team marketplace guide](https://cursor.com/docs/plugins)

## Start a portal and verify the tools

Install the [CLI and connectors](/start/install/) so the agent can start the `seikika` executable. The plugin's MCP entry runs `seikika mcp` and connects to `http://127.0.0.1:8080` by default. Start a portal separately with `seikika serve`. You can use the [fixture portal](/start/portal/#1-start-the-portal) for a local trial. For the fixture portal, set `SEIKIKA_AS=bob` in the environment that launches the harness. Open a new agent session and list MCP tools. Look for `get` and `scorecard_status`.

Configure another portal URL and credentials in the harness if needed. Store credentials using the harness's secret mechanism. [Connect a client](/agents/reads/#connect-a-client)
