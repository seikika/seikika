---
title: Seikika vs Cortex
description: When to choose Seikika or Cortex for scorecards and engineering intelligence.
sidebar:
  order: 4
relationship: replace
peer: Cortex
peer_url: https://www.cortex.io/
last_verified: 2026-11-26
claim_sources:
  - https://github.com/seikika/seikika/blob/main/docs/research.md
---

If you already track services and standards in Cortex, start with a scorecard your team relies on. Cortex hosts the catalog and scorecards. Try expressing the same requirement in Seikika if you need to review it alongside code and compare changes with a baseline in Git-based CI.

| Area | Cortex | Seikika |
|---|---|---|
| Catalog | Entities in Cortex with repository descriptors | Kinds and entities mapped by the portal manifest |
| Standards | Scorecards with Cortex Query Language (CQL) rules | Scorecards with Common Expression Language (CEL) rules |
| Git workflow | Scorecards can be managed as code | The manifest, packages, and baseline live with the code |

If you use both systems, choose which one owns each standard. A Seikika [repo portal](/start/quickstart/) can check a repository alongside a Cortex catalog. A migration requires mapping the descriptors and rules you use.

See [Cortex documentation](https://docs.cortex.io/) for current product options and [Seikika scorecards](/concepts/scorecards/) for local levels and baselines.

## Compare one rule before translating it

Choose a service with a scored field and one with the field missing. With your team’s current Cortex rule and a proposed Seikika rule, record how each handles both services. Decide which team owns the definition and whether a repository reviewer needs the result before merge.
