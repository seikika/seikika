---
date: 2026-12-27
---

# A second look at what Backstage plugins read, and rebuilding one

This is operator and user work, top-down. It continues
[which plugins teams install](2026-12-26-which-backstage-plugins-teams-install-and-the-tools-behind-them.md).

**Result.** The tool packages read the list, instance, label, query and pipeline forms of eight annotations. They showed
nothing for them before. A fresh agent rebuilt Backstage's entity feedback plugin as a surface and a card, and was
stopped once: nothing could place the card on the page of a kind that a package defines. That is possible now.

## What teams use in the plugins

Four agents read the code of the plugins that the first round had marked partial, their changelogs and their issues,
and ran the build against stand-ins. No account with a vendor was used. The gaps they ranked first, and what was done:

| Gap | Now |
|---|---|
| Jenkins lists and `eu:job`, SonarQube `eu/key`, Jira `eu/PAY`, Sentry `org/project` | Read. An operator's expressions have `split` |
| Argo CD `app-selector` | One label. A selector of several terms is not read |
| Jira components, labels and JQL | Read, JQL in a panel of its own |
| Azure `build-definition` | Read. Both requests exist in Microsoft's description of the API |
| GitHub runs of the default branch only | A panel of its own |
| Two servers of one tool | A package can be included again with `suffix` and `instance` |
| A decision's status and date | Beside the page in the list, and front matter above it |
| A radar entry's earlier advice | In the entry's `history`, on its page |
| Workloads on a Backstage Resource | Shown as a Component's are |
| Facts of Tech Insights | The `tech-insights` package. Its routes were read in the plugin's backend, version 3.4.0 (Apache-2.0) |
| A second page of a `with` request | Read when the request has `items` or `next` |
| An announcement behind 100 unread notifications | Still the banner |

Not done: SCIM `PATCH` after a restart, catalog files from GitLab, Azure DevOps and Bitbucket, reminders for a
campaign, and the history of results.

`scripts/tool-panels-acceptance.sh` serves the example portal and checks each form. The answers for Jira's query, Azure's
list of pipelines and Tech Insights are written by hand.

## Rebuilding a plugin

An agent that had not seen this repository's code got the plugin's published source, a build and the guides, and was
asked to give a team the same thing in Seikika. It is a trial of the guides, not a benchmark, and says nothing about
how much work it is compared with Backstage.

**Entity feedback** (`@backstage-community/plugin-entity-feedback`): people rate a component and write what is wrong,
and its owners read the answers. The result works in Chromium for an owner, someone else and an administrator, and
survives a restart. It is about 360 lines. What the agent met:

| Met | Now |
|---|---|
| The card cannot be placed, because the Backstage package defines `Component` | `display.pages` in the portal's manifest |
| A plain `fetch` in the card gets 401 in development mode | The card receives a `fetch` that is signed in |
| The card cannot leave the page after it asked its backend | `hide()` |
| Nothing says how a surface knows an owner | `caller.seesOwnerFacet` in `GET /v1/entities/{id}` |
| A caller with a `read` token could change what the surface keeps | The surface receives `seikika-scope` |
| Every entity page logs a 404 for an ownership claim it does not have | Asked for only when there is a claim |

**Code coverage** (`@backstage-community/plugin-code-coverage` and its backend): CI posts a report for a component, and
the page shows the current coverage, a history chart and the files. Another agent did it on a build with the changes
above. It works in Chromium for an owner and someone else, after a restart, for Cobertura, JaCoCo and LCOV. Four
reports gave the same totals as Backstage's own converters. The JaCoCo report was written by hand, and GitHub, the
identity provider and the CI job were stand-ins. It is about 375 lines and 99 lines of manifest. What the agent met:

| Met | Now |
|---|---|
| A 6.2 MB report gets 413 | `maxRequestMiB` for a surface. The guide says that a compressed body passes |
| A misspelled component in `display.pages` looks like one with no data | The browser's console names it. `validate` cannot know what a build contains |
| "0 of 0 pass" for a reader who may not see the rules | "Restricted" |
| No recipe for a program that posts to a surface | "Accept data from CI" in the surfaces guide |
| `seikika init` from this build includes the released Backstage package, which lacks `annotations` | Open. It ends when the version of the build is released |

**Cost Insights** (`@backstage-community/plugin-cost-insights`): a team sees what its software costs and how that
changes. A new agent built a card for the page of a team and of a component, with a surface that asks a stand-in for the
billing API. It works in Chromium for members of the team, others and an administrator. It is 249 lines of JavaScript
and TypeScript, and about 35 lines of manifest and policy. What the agent met:

| Met | Now |
|---|---|
| `caller.seesOwnerFacet` is false for the members of a team on its own page, because the policy that `init` writes says nothing about groups | `type group` has `can_view_details: member` in a new portal, and the access guide has the line for others |
| A member of a team passes the same check on each parent team, so a sum over a parent could show another team's cost | The surfaces guide says to check each team before adding up |
| `doctor` says nothing about a surface whose program is missing | It lists each surface |
| The log calls a surface a connector when its secret has no value | It names the configuration |

**PuppetDB entity provider** (`@backstage-community/plugin-catalog-backend-module-puppetdb`): the machines that Puppet
manages appear in the catalog. Another agent built a connector with the Node SDK, 66 lines, a
transformer of a company's own and 29 lines of mapping, against a stand-in for PuppetDB. `connector test` passes its 17
checks. Wrong and empty answers of the source removed nothing. What the agent met:

| Met | Now |
|---|---|
| When a source drops nearly all its records, only the log says that the portal kept them, and an SDK connector cannot accept it | Operations shows it and an administrator accepts it. A metric counts it |
| 5 missing records and 1 new one is 83%, so the 5 are removed. The guide did not say that new records count | The guide says so. The rule stays |
| An error in the company's own function reaches the log as `source failed` | The SDKs also log the error's name and the lines that threw it |
| A kind of the connector's own breaks `dependsOn: [resource:…]` in existing catalog files | A text for the connector guide says how to send `Resource` records |
| The page of a team shows the kind's name instead of its title, and Refresh is offered to people who may not use it | Open |

**ServiceNow scaffolder module** (`@backstage-community/plugin-scaffolder-backend-module-servicenow`): people ask for
access to a database, a manager approves, and a request is filed; or they report an incident for a service. Another
agent built both with a command of 45 lines and 174 lines of manifest, against a stand-in for ServiceNow. Both work in
Chromium for the requester, a member of the team and its manager. What the agent met:

| Met | Now |
|---|---|
| Nothing says how a command returns `outputs`, so a request that was filed ended as failed | The actions guide says it |
| The number of the filed request is unknown while the portal checks the effect, and lost when it is killed then | Stored as soon as the command ends |
| `serve --stop` waits for the check, up to five minutes | The next server goes on with the check |
| What a failed command wrote to standard error is nowhere | In the server's log |
| A permission rule that fails hides the entity from everyone, and the log says nothing | The log says so, as Operations and `report` did |
| An action cannot say for which entities of a kind it is, a missing group of approvers is accepted, and the number is not on the page that ends the run | Open |

**A processor of the company's own**: the kind `Dataset` in catalog files, with checks, relations, an owner taken from
the producing component, a steward from another service, and restricted datasets that most people may not see. The
processor was written for this trial. Another agent rebuilt it with a connector of 124 lines, 109 lines of manifest and
13 of permission model, and searched 197 API reads and 83 MCP calls for restricted names. Nothing showed to a person
without access. An administrator without access could read them at `/v1/ops/derived`. What the agent met:

| Met | Now |
|---|---|
| `/v1/ops/derived` and static reports ignore the policy, and no page says so | The access guide says it |
| A rule that reads a relation hides every dataset | The access guide says it, and the log |
| The connector guide says that a custom kind needs Backstage's catalog, and that an entity cannot be refused | A text for the connector guide |
| The protocol page does not mention the `log` message, and the SDKs cannot send one | The protocol page has it. The SDKs are open |
| The other side of a relation reads backwards on the connections map | Open |
