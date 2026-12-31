---
title: Setup tests against Backstage
description: See how coding agents set up a Seikika portal and a Backstage portal for the same task, including the tests that Seikika lost.
sidebar:
  order: 3
last_verified: 2026-12-29
---

Coding agents set up Seikika and Backstage portals for the same tasks, and we counted their tool calls, tokens and time. Seikika lost most of the tests of the first task. This page has the results and their limits. To decide between the products, start with [Seikika vs Backstage](/compare/backstage/).

## Four rounds over the catalog API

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

## A later test with browser sign-in

**A second task, on another catalog, gave one win for Seikika and five inconclusive tests.** The portals needed browser sign-in, an API token and PostgreSQL. Agents started either from existing catalog files or from repositories that had none. All 24 scored portals passed, six per product and start.

| Median per agent | From catalog files: Seikika | From catalog files: Backstage | Without catalog files: Seikika | Without catalog files: Backstage |
|---|---|---|---|---|
| Tool calls | 10 | 10.5 | 7.5 | 9 |
| Tokens | 88,875 | 93,019 | 74,663 | 77,222 |
| Time | **154 s** | 720 s | 112 s | 212 s |

Seikika was again an unreleased build whose connectors came from a stand-in on the same machine. **Much of the difference in time went to a weakness of Backstage that our guide names without a remedy.** One catalog file with an error stops updates from every repository. Five of the six Backstage agents wrote a module for it, which our checks did not ask for. An independent agent's rough estimate, which is not part of the registered test, puts the Backstage median at about 362 seconds without that work. Seikika is still faster by that estimate, but not by the strictest one. We replaced two Backstage runs after faults of our test machine, and no result changes with them counted. Read the [results and limits](https://github.com/seikika/seikika/blob/main/experiments/setup-signin-ab/RESULTS.md).
