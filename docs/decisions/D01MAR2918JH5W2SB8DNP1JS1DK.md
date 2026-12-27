---
id: D01MAR2918JH5W2SB8DNP1JS1DK
decided: 2026-12-26T02:20:00Z
---

# What other tools know is shown through panels, read by one connector that takes settings

## Context and Problem Statement

This is top-down work, on the central portal. The `panels` rule is about the box. The `http` connector is a
tool in it, and `packages/tools` holds settings for that tool. It was made in a coding session and awaits
the owner's review in the pull request. [Design](../design/tool-panels.md)

**Problem.** Of the 32 most downloaded plugins that are not part of Backstage itself, about half show another
tool's data on a component's page: builds, pull requests, incidents, errors, code quality. Seikika showed
none of it there, apart from Kubernetes workloads. Each plugin is a frontend, a backend and often a
proxy route. Writing a connector in Rust for each tool would take the same effort again for every tool, and
an operator could not add one that nobody here has thought of.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| How does a tool's data reach a page? | A `panels` rule in the manifest: which kinds, the entity's key in the tool, and what one line says |
| Who reads the tool? | `seikika-connector-http`, from settings: a request, and expressions that pick fields. It sends `GET` only |
| Is the data stored? | Not by default. The portal asks when someone looks, repeats an answer for a minute from memory, and stores nothing. A rule with `key` shows stored records instead, as Argo CD's does |
| Who may see it? | Whoever may view the entity and holds the rule's `facet` |
| Can a scorecard read it? | No. A rule needs evidence that stays the same between two runs of one snapshot. Store the records and map them to a field instead |
| How is a component found in a tool? | By the annotation its Backstage plugin reads, so catalog files do not change |
| What is a package? | One directory in `packages/tools` for each tool. It has settings and no code |

**What this replaces.** [D01M944WKK8VSJEPRFPPDH137R7](D01M944WKK8VSJEPRFPPDH137R7.md) planned to read on-call
and issue tools through Singer and Airbyte adapters, with SonarQube as a first-party connector. It deferred a
declarative HTTP connector to a benchmark. For data that people look at on a page, this decision takes that
connector now. The adapters remain the way to load a tool's whole history. That decision also froze the
connector protocol. This adds no message: a live panel uses the `read` command of
[D01MAQJ18FJ068B95VXAW1ER76V](D01MAQJ18FJ068B95VXAW1ER76V.md).

## Considered Options

**Alternatives.**

| Option | Why not |
|---|---|
| Run Backstage's plugins | Their API changes with most releases, and they need Backstage's app and its permission model ([compatibility](../design/backstage-compatibility.md)) |
| A proxy to each tool, with frames or scripts in the page | Its permission is one for every request, so the entity's own permission could not limit it |
| Collect everything on an interval | A tool holds thousands of builds and issues that nobody opens, and rate limits would decide how fresh the few are |
| One first-party connector for each tool | Better where the tool also acts or needs reasoning, as Argo CD and Kubernetes do. Too much for "list the last ten builds" |
| Embed the tool's own dashboard | It shows what the browser's session at the tool allows, and an agent cannot read it |

## Consequences

**Limits.** An API that needs `POST`, such as GraphQL, cannot be read. A connector must run in the image. At
most eight live reads run at once on each instance. Whoever edits a catalog file chooses which project of a
tool it shows, as in Backstage: the portal's account decides what can be read at all.

## Confirmation

**Evidence.** [The ranking and the trials](../research-log/2026-12-26-which-backstage-plugins-teams-install-and-the-tools-behind-them.md).
Panels were read from real servers for GitHub, GitLab, SonarQube, Grafana and Jenkins. PagerDuty, Sentry and
Jira answered only through stand-ins made from their published references.

**Owner and reopening.** The portal maintainers own `panels`, and the connector maintainers own the `http`
connector and the packages. Reopen it when a tool that operators ask for cannot be read with `GET`, when a
tool's real answer differs from its stand-in, or when a scorecard needs what a panel shows.
