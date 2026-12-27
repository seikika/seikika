---
title: Seikika vs Backstage
description: Compare the two portal frameworks, see what a move carries over, and plan a small pilot beside an existing catalog.
sidebar:
  order: 2
relationship: replace
peer: Backstage
peer_url: https://backstage.io/
last_verified: 2026-12-25
claim_sources:
  - https://backstage.io/docs/overview/what-is-backstage/
  - https://backstage.io/docs/features/software-catalog/descriptor-format/
  - https://github.com/seikika/seikika/blob/main/experiments/backstage-compare/RESULTS.md
---

Backstage is an open-source framework for composing a portal application with plugins. Seikika is an open-source framework for configuring a catalog, standards, and actions in Git. You can start with Seikika's repository checks while your team keeps using an existing Backstage portal.

## Compare capabilities

| Area | Backstage | Seikika |
|---|---|---|
| Catalog | `catalog-info.yaml`, catalog providers, and a standard entity model | Portal-defined kinds and fields populated by connectors |
| Configuration | A TypeScript application, plugins, and `app-config` | A portal manifest and versioned packages |
| Developer workflows | Software Templates, TechDocs, and plugins | Repository reports, scorecards, and configured self-service actions. In the Next edition, an action [creates a repository from a template](https://seikika.com/next/operators/create-service/) on GitHub, or [runs a Backstage template file](https://seikika.com/next/operators/backstage-templates/) |
| Documentation | TechDocs builds sites with MkDocs. API pages support OpenAPI, AsyncAPI, and GraphQL | The Next edition displays [TechDocs folders and OpenAPI files](https://seikika.com/next/operators/documentation/) without a build. MkDocs plugins do not run |
| Kubernetes | The plugin shows a component's workloads, logs and metrics, and reads clusters when a page opens | The Next edition shows [a component's workloads](https://seikika.com/next/operators/kubernetes/) from the same annotations, with events, current CPU and memory use, and logs if the operator allows them. It has no shell |
| Sign-in | A sign-in page with built-in providers and resolvers | A proxy or identity provider in front of the portal, which checks its token. In the Next edition, the portal [signs people in](https://seikika.com/next/operators/browser-sign-in/) with one OpenID Connect provider |
| Permissions | A policy written in TypeScript | An OpenFGA authorization model with tests |
| Integrations | A broad plugin and provider ecosystem | First-party connectors and a protocol for custom connectors. The Next edition shows [builds, incidents, errors and code quality](https://seikika.com/next/operators/tool-panels/) from twelve tools on the pages of a component and its team, and a tech radar. Few of the other plugins have an equivalent |
| Deployment | Build, configure, and run the portal app | Run the CLI for one repo or deploy a shared service with Postgres |

See [Backstage's feature overview](https://backstage.io/docs/overview/what-is-backstage/), [Backstage deployment docs](https://backstage.io/docs/deployment/), and [Build a portal](/operators/).

Choose Backstage when your teams rely on templates with scaffolder actions of your own or that publish outside GitHub, MkDocs plugins in their TechDocs, or other particular plugins. Try Seikika when you want a committed baseline for a set of repositories or want to review catalog and standards configuration in Git.

## Pilot alongside an existing catalog

1. Choose one repository. Record its Backstage entity reference, declared owner, and any dependency or lifecycle fields your team uses. Keep Backstage as the source for those values while you evaluate the pilot.
2. Run [Gate pull requests](/operators/ci/) on that repository to add a local standards baseline. This workflow reads the checkout and runs independently of Backstage.
3. If you also need a shared catalog, import it with the [Backstage connector](/connectors/backstage/). It reads a running Backstage through its catalog API with a read-only token. The [Backstage package](/packages/backstage/) maps components, APIs, systems, domains, resources, groups and users.
4. Compare the resulting fields and ownership evidence with the Backstage entity. Check how both portals handle a conflicting owner and a user who lacks access. Document which system owns each field before relying on both catalogs.

## Move the catalog to Seikika

[Move from Backstage to Seikika](https://seikika.com/next/operators/migrate-from-backstage/) takes one Backstage catalog from import to cutover, in the Next edition. There, a portal can then [read the catalog files itself](https://seikika.com/next/operators/catalog-files/). Clients that call Backstage's catalog API can keep calling it, because Seikika [answers the same API for reads](/connectors/backstage/surface/).

Plugins, sign-in providers and permission policies do not carry over. In the latest release you rebuild templates as [self-service actions](/operators/actions/). The Next edition [runs template files that publish to GitHub](https://seikika.com/next/operators/backstage-templates/). You rebuild policies as an [authorization model](/operators/access/), and sign-in with a proxy. The latest release has no replacement for TechDocs. The Next edition [reads TechDocs folders as they are](https://seikika.com/next/operators/documentation/), without MkDocs plugins. In the latest release you also write the mapping from your descriptor files if you turn Backstage off, because the packaged importer reads a running Backstage backend. The Next edition reads the files itself.

## Compare the effort to set up a portal

**Seikika lost on tool calls in all four rounds, and on tokens in three. It won on time in the fourth, for a new installation with an unreleased build.** Of twelve tests Seikika lost seven, won one, and four were inconclusive. In each round, ten coding agents set up a portal over the same 48 catalog entities, five per product. All forty portals passed the same six checks of their catalog API.

| Median per agent | Round 1 | Round 2 | Round 3 | Round 4 |
|---|---|---|---|---|
| Tool calls, Seikika | 27 | 14 | 11 | 9 |
| Tool calls, Backstage | **12** | **6** | **6** | **6** |
| Tokens, Seikika | 159,708 | 87,262 | 83,362 | 69,985 |
| Tokens, Backstage | **95,336** | 65,647 | **66,510** | **63,500** |
| Time, Seikika | 490 s | 575 s | 129 s | **81 s** |
| Time, Backstage | 543 s | 334 s | 207 s | 187 s |

Bold marks the lower side of a difference that passed the test set before the round. The others were inconclusive, which does not mean equal.

Backstage was version 1.58.0 in every round. Seikika was 0.17.0 in round 1 and an unreleased development build after that.

- **Round 1:** no Seikika connector read groups and users from `catalog-info.yaml` files, so each agent wrote a reader.
- **Round 2:** Seikika had that connector, and both products' documentation held a guide for the task. All Backstage agents took a longer optional route in theirs.
- **Round 3:** `seikika init` wrote the portal from the catalog files, and Seikika noticed edited files on local disk within seconds. A portal that reads GitHub still waits for its interval. Backstage's guide had a shorter refresh interval and no optional route.
- **Round 4:** `seikika install` fetched the connectors and the permission server. The connectors came from a stand-in on the same machine, because the build had no release. We replaced one Backstage run after our test machine ran out of disk space. The rules we had set did not cover that fault. With the replaced run counted instead, Seikika still wins on time, but its two losses in this round become inconclusive.

The time result covers a new installation, and includes the checks that each agent chose to do. Backstage creates and builds an app, and Seikika's programs come ready to run. If you already run Backstage, it says nothing about your portal.

We wrote both guides, and we changed Seikika after each of the first three rounds because of what they showed. The rounds had different conditions, so do not read a change between them as an improvement.

One model did every setup in these four rounds, on one catalog in Backstage's own format. They covered the catalog API, not the web interface or browser sign-in. Read the method and limits of [round 1](https://github.com/seikika/seikika/blob/main/experiments/setup-ab/RESULTS.md), [round 2](https://github.com/seikika/seikika/blob/main/experiments/setup-ab-2/RESULTS.md), [round 3](https://github.com/seikika/seikika/blob/main/experiments/setup-ab-3/RESULTS.md) and [round 4](https://github.com/seikika/seikika/blob/main/experiments/setup-ab-4/RESULTS.md).

### A later test with browser sign-in

**A second task, on another catalog, gave one win for Seikika and five inconclusive tests.** The portals needed browser sign-in, an API token and PostgreSQL. Agents started either from existing catalog files or from repositories that had none. All 24 scored portals passed, six per product and start.

| Median per agent | From catalog files: Seikika | From catalog files: Backstage | Without catalog files: Seikika | Without catalog files: Backstage |
|---|---|---|---|---|
| Tool calls | 10 | 10.5 | 7.5 | 9 |
| Tokens | 88,875 | 93,019 | 74,663 | 77,222 |
| Time | **154 s** | 720 s | 112 s | 212 s |

Seikika was again an unreleased build whose connectors came from a stand-in on the same machine. **Much of the difference in time went to a weakness of Backstage that our guide names without a remedy.** One catalog file with an error stops updates from every repository. Five of the six Backstage agents wrote a module for it, which our checks did not ask for. An independent agent's rough estimate, which is not part of the registered test, puts the Backstage median at about 362 seconds without that work. Seikika is still faster by that estimate, but not by the strictest one. We replaced two Backstage runs after faults of our test machine, and no result changes with them counted. Read the [results and limits](https://github.com/seikika/seikika/blob/main/experiments/setup-signin-ab/RESULTS.md).

## Read the product benchmarks

Seikika's published comparison used Backstage 1.57 and a pinned Seikika build to measure performance and deployment properties. In that environment, Seikika served the tested entity reads faster and used fewer resources. Backstage covered more capabilities. See the [benchmark methods, results, and limitations](https://github.com/seikika/seikika/blob/main/experiments/backstage-compare/RESULTS.md) and the [report's comparison view](/report/#compare).

The [documentation gap analysis](https://github.com/seikika/seikika/blob/main/docs/audits/public-docs-2026-11-26.md) evaluates a different question: how well the public docs help readers finish their work.
