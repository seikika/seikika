---
title: Seikika and DX Fabric
description: Compare DX Fabric catalog and scorecards with Seikika portal and repository workflows.
sidebar:
  order: 8
relationship: complement
peer: DX Fabric
peer_url: https://docs.getdx.com/fabric/overview/
last_verified: 2026-11-26
claim_sources:
  - https://docs.getdx.com/fabric/overview/
  - https://getdx.com/
  - https://github.com/seikika/seikika/blob/main/docs/research.md
---

Pick a question you answer with a SQL scorecard in DX Fabric. Which data does the query need, and who owns it?

DX Fabric combines a catalog, SQL scorecards and self-service workflows in an engineering intelligence platform. In Seikika you configure a portal in code and evaluate records supplied by connectors and tools. Trace the inputs before deciding whether to move the check.

| Need | Where to look |
|---|---|
| Surveys or engineering productivity analytics | DX |
| A hosted catalog with SQL checks | DX Fabric |
| Local repository checks and a committed CI baseline | Seikika |
| A portal you configure, deploy, and operate | Seikika |

If you use both, decide which system owns each catalog field and standard. Evaluate a connector against the specific data you need to share. DX Fabric's SQL examples are particularly relevant when a rule spans several catalog entities.

See [DX Fabric](https://docs.getdx.com/fabric/overview/), [DX Scorecards](https://docs.getdx.com/scorecards/overview/), and [Seikika scorecards](/concepts/scorecards/). Seikika's [developer experience benchmarks](/concepts/dx-benchmarks/) are a research program run in this repository.

## Choose where a check belongs

Take a question your team asks in DX Fabric. Write down which entities and joins the answer needs. If the intended decision is whether a single repository change can merge, try that check against a local baseline. If the answer depends on fleet-wide SQL or survey data, evaluate it where that data already lives.
