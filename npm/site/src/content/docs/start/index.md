---
title: Documentation
description: Find the Seikika guides, examples, and reference for your task.
---

Seikika helps a team decide whether a change meets its engineering standards. In one repository, the command-line interface (CLI) compares new findings with a baseline saved in Git. In a shared portal, people can trace a score or ownership claim back to the records behind it. [Read the project charter](/philosophy/)

Turn a lesson from a review into a check the next contributor can run. Keep an example of the mistake, show how to fix it and explain when someone still needs to review the change.

## Start with one task

**Choosing a developer portal?** [See your own services in one](/start/your-services/), then read [Seikika vs Backstage](/compare/backstage/) and the [questions to ask before you choose](/compare/choosing/).

**Share a testing standard across Python and Rust.** [Try OpenClauseSpec](/start/openclausespec/) with two archived test runs, then write a local rule and share it with another team. Browse [Seikika’s standards handbook](/standards/handbook.html) for worked examples and exceptions.

<ul class="task-choices">
<li><strong>See your own services in a portal</strong>Point Seikika at the repositories on your laptop. Get a page for each service with its owner and what it depends on, without a database or an account.<br><a href="/start/your-services/">Create a portal on your machine</a></li>
<li><strong>Audit CI across an organization</strong>Start with a group inventory, share a local report, and trace a failing project through remediation.<br><a href="/examples/">Explore the operator examples</a></li>
<li><strong>Review a change in one repository</strong>Rename a file in a practice checkout. See which link breaks, why continuous integration (CI) would block the change, and what clears the finding.<br><a href="/start/quickstart/">Try the repository quickstart</a></li>
<li><strong>Find who owns a repository</strong>Inspect a catalog where the service descriptor and Git’s CODEOWNERS file name different teams. See what the portal can verify before assigning work.<br><a href="/start/portal/">Explore a portal</a></li>
</ul>

Already have a repository in mind? Start with a recent review and [audit one expectation your team relies on](/start/quickstart/#audit-your-repository).

## Configure a portal for your team

| What you need | Where to start |
|---|---|
| Use Seikika in one repository to keep existing debt from growing | [Set up a ratchet](/operators/ratchets/) |
| Bring in repositories, owners, or tool findings | [Browse connectors](/connectors/) or [set up GitHub](/connectors/github/) |
| Adopt checks with known inputs and fixtures | [Browse standards packages](/packages/) |
| Choose data sources, test rules, and operate a catalog | [Build a portal](/operators/) |
| Onboard a coding agent and run checks at commit and push | [Use Seikika in a repository](/agents/repository-workflow/) |
| Offer actions owned by several repositories | [Federate repository actions](/operators/federate-actions/) |
| Share a report readers can open without a server | [Generate and host a static report](/operators/publish/) |
| Share a standard you maintain | [Publish a standard](/authors/) |
| Build a script, app, or agent that reads a portal | [Use a portal](/users/) |
| Contribute to Seikika or its docs | [Build Seikika](/maintainers/) |

## Explore further

- [View the public organization scorecards](/demo/organization/), or browse [Seikika's portal over its own code](https://demo.seikika.com/). It has one service, and shows no teams, APIs or builds.
- [Follow a live request in Grafana](/demo/observability/) using the demo's OpenTelemetry metrics, logs, and traces.
- [Browse Reference](/reference/) for APIs, CLI commands, SDKs, and schemas.
- [Install Seikika](/start/install/) or check [what Seikika supports](/concepts/capabilities/).
- [Browse this repository's report](/demo/report/) to see scores, evidence, and fixes.
- [Compare Seikika with Backstage and other tools](/compare/) and see how [developer experience benchmarks](/concepts/dx-benchmarks/) are run.
- [Find a command](/start/cli/), [look up a term](/concepts/glossary/), or [troubleshoot a problem](/start/troubleshooting/).
- [Hear a challenge to a standard](/philosophy/dissent/) when teams have evidence that a rule gives the wrong advice.
