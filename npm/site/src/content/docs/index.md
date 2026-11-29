---
title: Seikika
description: Audit the standards behind your software, check the evidence, and share what works across teams.
---

Seikika helps people and agents make good software by improving the standards behind it. Start with one repository. Find a check or review practice the team relies on, ask what it protects, and see what the evidence actually shows. [Read the project charter](/philosophy/) · [Audit your repository](/start/quickstart/#audit-your-repository)

Use the command-line interface (CLI) to check a standard locally. A shared developer portal lets teams find software and its owners, inspect results, and offer self-service actions.

Bring data into your portal from GitHub, GitLab, local tools, or an identity provider. [Browse connectors](/connectors/) · [Set up GitHub](/connectors/github/)

Add ready-to-use checks for your repository or service. [Browse standards packages](/packages/)

Learn how teams can question a standard and what its author owes them when they do. [Research on dissent](/philosophy/dissent/)

## Start with one task

| If you want to | Start here |
|---|---|
| Audit a standard and try a repository check | [Quickstart](/start/quickstart/) |
| Start a local portal and look up a service | [Explore a portal](/start/portal/) |
| Configure, deploy, or maintain a portal | [Build a portal](/operators/) |
| Offer actions from several repositories | [Federate repository actions](/operators/federate-actions/) |
| Publish a report on a static host | [Generate and host a static report](/operators/publish/) |
| Share standards or write a connector | [Publish a standard](/authors/) |
| Use a portal from a script, an app, or an agent | [Use a portal](/users/) |
| Change Seikika or contribute to the docs | [Build Seikika](/maintainers/) |

In a repo portal, a **scorecard** groups rules such as “include a README.” The report shows which rules failed, what Seikika found, and what you can change. Save those results in Git to catch regressions in continuous integration (CI).

A running portal serves a **catalog** of software, teams, and their relationships. You can query it from the web interface, the CLI, the HTTP API, or Model Context Protocol (MCP).

## Explore further

- [Browse the hosted demo](https://demo.seikika.com/) or [view the public organization scorecards](/demo/organization/). Operations requires sign-in.
- [Follow a live request in Grafana](/demo/observability/) using the demo's OpenTelemetry metrics, logs, and traces.
- [Browse Reference](/reference/) for APIs, CLI commands, SDKs, and schemas.
- [Install Seikika](/start/install/) or check [what Seikika supports](/concepts/capabilities/).
- [Browse this repository's report](/demo/report/) to see scores, evidence, and fixes.
- [Compare Seikika with Backstage and other tools](/compare/) and see how [developer experience benchmarks](/concepts/dx-benchmarks/) are run.
- [Find a command](/start/cli/), [look up a term](/concepts/glossary/), or [troubleshoot a problem](/start/troubleshooting/).
