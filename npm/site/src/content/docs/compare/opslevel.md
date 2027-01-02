---
title: Seikika vs OpsLevel
description: When to choose Seikika or OpsLevel for catalog rubrics, scorecards, and campaigns.
sidebar:
  order: 5
relationship: replace
peer: OpsLevel
peer_url: https://www.opslevel.com/
last_verified: 2026-11-26
claim_sources:
  - https://github.com/seikika/seikika/blob/main/docs/research.md
---

Who should operate the catalog? OpsLevel hosts the catalog, quality checks and campaigns. In Seikika you configure the catalog in Git and can run the scorecards locally or in CI. Try one requirement on the same service before comparing adoption across teams.

| Area | OpsLevel | Seikika |
|---|---|---|
| Catalog | Catalog entries and optional `opslevel.yml` descriptors | Manifest-defined kinds with connector data |
| Quality model | Rubrics, levels, and checks | Scorecards with levels and rules |
| Improvement | Campaigns that track changes across components | Campaigns and a committed baseline that catches regressions |

Evaluate OpsLevel when you want a managed catalog and your team uses its checks. Evaluate Seikika when your team wants to share standards as packages and run the same check from a checkout and CI. If you use both, decide which system owns each check and what results you want to share.

See [OpsLevel checks](https://docs.opslevel.com/docs/getting-started-with-checks), [OpsLevel campaigns](https://docs.opslevel.com/docs/getting-started-with-campaigns), and [Seikika scorecards](/concepts/scorecards/).

## Pilot a single campaign

Choose one requirement and two services with known results. Ask a service owner to find the unmet check in each system and identify the next repair. Then ask the standards owner where they would review a threshold change. Those answers distinguish the needs of the service team from the needs of the team running the campaign.
