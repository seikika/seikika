---
title: What Seikika supports
description: Choose a repo portal, served portal, federated action, or static report and check feature availability.
sidebar:
  order: 1
---

Send a static report to a colleague who wants to review the results from a particular build. Run a portal if they need to look up a service as it changes. For a check on each pull request, start with continuous integration (CI) in one repository.

A parent portal becomes useful when several repositories offer actions and you want one place to request them.

To try the capabilities in the table, see [Install Seikika](/start/install/). To compare versions, see [Releases and upgrades](/start/versions/).

| You need to | Use | Start here |
|---|---|---|
| Score a checkout and catch regressions | A repo portal with `seikika report` and a committed baseline | [Quickstart](/start/quickstart/) |
| Read a current catalog, with permissions for each caller | A served portal and its browser, CLI, HTTP, or Model Context Protocol (MCP) interface | [Explore a portal](/start/portal/) |
| Ask a connector for updated facts about one entity | A targeted refresh and a read on the new snapshot | [Refresh an entity](/users/refresh/) |
| Collect facts from a data source | Records from GitHub, GitLab, local tools, or an identity provider | [Connector directory](/connectors/) |
| Offer repository actions from one place | A parent portal that discovers, approves, and runs child actions | [Federate repository actions](/operators/federate-actions/) |
| Define a change and check that it worked | An action with inputs, an executor, and tests | [Define a self-service action](/operators/actions/) |
| Share a snapshot that works offline or on a static host | One HTML file, or a snapshot published through Astro | [Generate and host a static report](/operators/publish/) |
| Browse scores from several repositories together | A parent report that composes published child snapshots and labels their sources | [Explore the organization snapshot](/demo/organization/) |
| Measure improvement against an existing standard | A campaign with a goal over one or more scorecards | [Track progress and change a standard](/operators/standards/) |
| Record a judgment that needs human or agent review | A rubric and an assessment tied to a specific entity version | [Assess a catalog entity](/operators/assessments/) |

## Planned capabilities

- Report composition uses the child snapshots available to the parent at build time. Continuously pushing results from running children into a parent and evaluating hierarchy-wide roll-up rules are separate proposals. [Federation design](https://github.com/seikika/seikika/blob/main/docs/design/federation.md)
- The built-in browser interface lists available actions on an entity. Use the CLI, HTTP, or MCP for the supported action operations. Dedicated action and approval pages, shared run ownership across server instances, and resumable executor steps remain planned. [Federated action design](https://github.com/seikika/seikika/blob/main/docs/design/federated-actions.md#72-deferred-with-the-reason)
- Seikika exports a static report page and the data for your own site. Native multi-page generation remains proposed. [Static site and federation proposals](https://github.com/seikika/seikika/blob/main/docs/design/repo-portals.md#5-proposed-a-static-site-and-static-federation)
- Operators can plan against local fixtures. Live remote planning and managed preview environments remain planned. [Change a portal](/operators/portal/)
