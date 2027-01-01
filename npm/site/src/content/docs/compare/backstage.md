---
title: Seikika vs Backstage
description: Decide between Seikika and Backstage. Compare features, maturity, your own plugins and upgrades, and see what a move carries over.
sidebar:
  order: 2
relationship: replace
peer: Backstage
peer_url: https://backstage.io/
last_verified: 2026-12-29
claim_sources:
  - https://backstage.io/docs/overview/what-is-backstage/
  - https://backstage.io/docs/features/software-catalog/descriptor-format/
  - https://github.com/seikika/seikika/blob/main/experiments/backstage-compare/RESULTS.md
---

Backstage is a framework: you build your own portal application from its packages and plugins. Seikika is a ready-made portal, not yet at version 1.0: you run a published program and describe your catalog, permissions, standards and actions in files that you review in Git. Both are open source and run on your own servers.

## Decide which one fits

| Choose Backstage if | Consider Seikika if |
|---|---|
| You need a large community, companies that sell support, or a long record in production | You want standards that are checked, with evidence for each result, and accept a young product with one maintainer |
| Your teams rely on your own plugins or particular public ones | Most of what you need is a catalog, ownership, documentation, scorecards and actions |
| Your templates use your own scaffolder actions, or your TechDocs need MkDocs plugins | You do not want to build and upgrade a TypeScript application |
| You want to design the portal's pages yourself in React | You want to review catalog, permissions and standards as configuration, with tests |

You do not have to decide first. Both products read the same `catalog-info.yaml` files, so you can [see your own services in a Seikika portal](/start/your-services/) on your laptop and keep the files if you choose Backstage. If Backstage already runs, Seikika can read its catalog beside it.

## Compare capabilities

| Area | Backstage | Seikika |
|---|---|---|
| Catalog | `catalog-info.yaml`, catalog providers, and a standard entity model | Portal-defined kinds and fields populated by connectors |
| Configuration | A TypeScript application, plugins, and `app-config` | A portal manifest and versioned packages |
| Self-service | Software Templates with scaffolder actions | [Actions](/operators/actions/) with a preview, an approval and a check of the result. People request and approve them [in the browser](/users/actions/). An action can [create a repository from a template](/operators/create-service/) on GitHub, or [run a Backstage template file](/operators/backstage-templates/) that publishes to GitHub or GitLab |
| Standards | Tech Insights, a community plugin | [Scorecards](/concepts/scorecards/) with levels, evidence and a fix for each rule, and [checks in CI](/operators/ci/) that let old findings wait |
| Documentation | TechDocs builds sites with MkDocs. API pages support OpenAPI, AsyncAPI, and GraphQL | Displays [TechDocs folders and OpenAPI files](/operators/documentation/) without a build. MkDocs plugins do not run |
| Kubernetes | The plugin shows a component's workloads, logs and metrics, and reads clusters when a page opens | Shows [a component's workloads](/operators/kubernetes/) from the same annotations, with events, current CPU and memory use, and logs if the operator allows them. It has no shell |
| Sign-in | A sign-in page with built-in providers and resolvers | A proxy or identity provider in front of the portal, which checks its token. The portal also [signs people in](/operators/browser-sign-in/) with one OpenID Connect provider |
| Permissions | A policy written in TypeScript, or roles from a community plugin | An OpenFGA [authorization model](/operators/access/) with tests. You change who sees what by editing files, without a build. A change goes live when you restart the portal. In 0.20, it also needs an approval |
| Audit log | An auditor service that plugins call. It writes events to the backend's log | In the Next edition, the portal records [sign-ins, changes, approvals and refusals](https://seikika.com/next/operators/audit-log/). Administrators read them in the portal, and they are also in the server's log |
| Integrations | A broad plugin and provider ecosystem | First-party connectors and a protocol for custom connectors. Shows [builds, incidents, errors and code quality](/operators/tool-panels/) from twelve tools on the pages of a component and its team, and a tech radar. Of the 32 most downloaded plugins that are not part of Backstage, 11 have no equivalent in 0.23, cost insights among them. In the Next edition 6 have none: GraphiQL, Shortcuts, Q&A, Entity feedback, Todo and Confluence search ([list](https://github.com/seikika/seikika/blob/main/docs/research-log/2026-12-26-which-backstage-plugins-teams-install-and-the-tools-behind-them.md)) |
| Your own plugins | React and Node packages in the app | Seikika loads no Backstage plugins. [Decide what to build for each one](/operators/move-plugins/) |
| Deployment | Build, configure, and run the portal app | Run the published container image or program with your configuration and Postgres. In the Next edition this holds with [your own pages and components](/authors/portal-components/) too. In 0.23 and earlier you build the program yourself to add components |
| Upgrades | Update the packages of your app and your plugins, then build and test it | Replace the image or program. It changes its own database tables at the start. In 0.23 and earlier, if you add your own components, you build the program again for each release. [Check an upgrade first](/start/versions/#verify-an-upgrade) |
| Maturity | Open source since 2020, a CNCF project with a large community | First release in November 2026, before version 1.0, one maintainer. [Read the questions to ask first](/compare/choosing/) |

See [Backstage's feature overview](https://backstage.io/docs/overview/what-is-backstage/), [Backstage deployment docs](https://backstage.io/docs/deployment/), and [Build a portal](/operators/).

## Pilot alongside an existing catalog

1. Choose one repository. Record its Backstage entity reference, declared owner, and any dependency or lifecycle fields your team uses. Keep Backstage as the source for those values while you evaluate the pilot.
2. Run [Gate pull requests](/operators/ci/) on that repository to add a local standards baseline. This workflow reads the checkout and runs independently of Backstage.
3. If you also need a shared catalog, import it with the [Backstage connector](/connectors/backstage/). It reads a running Backstage through its catalog API with a read-only token. The [Backstage package](/packages/backstage/) maps components, APIs, systems, domains, resources, groups and users.
4. Compare the resulting fields and ownership evidence with the Backstage entity. Check how both portals handle a conflicting owner and a user who lacks access. Document which system owns each field before relying on both catalogs.

## Move the catalog to Seikika

[Move from Backstage to Seikika](/operators/migrate-from-backstage/) takes one Backstage catalog from import to cutover. A portal can also [read the catalog files itself](/operators/catalog-files/). Clients that call Backstage's catalog API can keep reading from it with a new address and token, because Seikika [answers most of the same reads](/connectors/backstage/surface/).

Plugins, sign-in providers and permission policies do not carry over. A portal [runs template files](/operators/backstage-templates/) that publish to GitHub or GitLab, when it supports their steps. If a template uses your own scaffolder actions, you rebuild it as [self-service actions](/operators/actions/). You rebuild policies as an [authorization model](/operators/access/), and sign-in with a proxy or [an identity provider](/operators/browser-sign-in/). Seikika [reads TechDocs folders as they are](/operators/documentation/), without MkDocs plugins.

## What we measured

These results are for release 0.20.0 or older. We have not measured later releases against Backstage.

**Setup effort: Seikika lost more tests than it won.** Coding agents set up both products in five rounds. For the first task, Seikika lost seven of twelve tests, won one, and four were inconclusive. It needed more tool calls than Backstage in all four rounds. For the second task, with browser sign-in, Seikika won one test, the time from existing catalog files, and five were inconclusive. [Results and limits of the setup tests](/compare/backstage-setup/)

**Speed and memory: Seikika was ahead in our test.** On one machine with 4 CPUs and 10,000 components, release 0.20.0 used about 217 MB under load, and Backstage 1.58.0 about 795 MB. Seikika answered about 35,700 requests a second for one entity, and Backstage about 2,200. Releases before 0.20 are slower than Backstage on the first read after a catalog change. We ran these tests ourselves, on one machine and with generated requests. [This measurement, all rounds, methods and limits](https://github.com/seikika/seikika/blob/main/experiments/backstage-compare/RESULTS.md)

**Community: Seikika is far behind.** We counted 4 contributors to Seikika and 2,826 to Backstage.

**Known vulnerabilities: neither product is free of them.** A scan found 17 in what release 0.20.0 ships, one of them of high severity, in the bundled OpenFGA 1.22.1. It found 87 in Backstage 1.58.0, 60 of them high. Release 0.21 bundles OpenFGA 1.23.1, and we have not repeated the scan for it. Scan the version you plan to run.

**Going back a version: one manual step** in release 0.20.0 of Seikika, and 1.2 on average for Backstage.

**Real services: many connections were never tried on the real thing.** Most integrations were tested against stand-ins or other people's software, not the vendor's own service. [What each one was tested against](https://github.com/seikika/seikika/blob/main/docs/design/integration-evidence.md)
