---
title: Four SDLC layers
description: See what operators, package authors, users, and maintainers build with Seikika.
---

When a rule blocks a pull request, who can change it? You might own the repository, someone else might have written the check, and a third person might have decided to require it. Seikika distinguishes four roles in the software development lifecycle (SDLC). You can hold several of them.

| Role | What you build | Start here |
|---|---|---|
| Operator | A portal with data sources, rules, and permissions | [Build a portal](/operators/) |
| Package author | Reusable standards, tests, and connectors | [Publish a standard](/authors/) |
| User | An app, script, check, or agent that uses the portal | [Use a portal](/users/) |
| Maintainer | The Seikika CLI, server, first-party connectors, and docs | [Build Seikika](/maintainers/) |

Maintainers release Seikika. Package authors publish standards against a known version. Operators include packages when they configure their portals. Users read the catalog and report gaps, such as a missing field or a rule that needs better evidence.

## What each role can do

| Role | Available | Planned |
|---|---|---|
| Operator | Validate, test, plan against fixtures, serve a catalog, and configure actions. In the Next edition, also plan against a running portal and verify a deployed one | Managed preview environments |
| Package author | Test, share by Git ref or container registry, and [install locked packages](/concepts/package-distribution/) | — |
| User | Read data through the CLI, HTTP, or MCP. Preview, request, and verify configured actions. | A generated client, service identities, and a deprecation feed |
| Maintainer | Build, test, and score Seikika. Check the public docs as part of CI. | See the [project roadmap](https://github.com/seikika/seikika/blob/main/docs/plan.md) for later work. |

Check [Releases and upgrades](/start/versions/) for the version that matches your work.
