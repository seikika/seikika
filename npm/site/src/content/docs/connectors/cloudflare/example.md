---
title: Worked example — Read an 80/20 production rollout
description: "An on-call engineer sees two Worker versions during a release."
sidebar:
  label: Worked example
  order: 3
---

An on-call engineer sees two Worker versions during a release. To interpret an incident report, they need to know how much traffic each version was assigned when the service catalog last checked.

## What the operator connects

The operator declares the production environment and its Worker, `seikika`. The Cloudflare connector reads the Worker selected by `seikika-demo@production`. The service catalog package checks the observed Worker name against the declaration before showing its history. [Configuration reference](/connectors/cloudflare/reference/)

## Read the result

From the root of the [v0.7.0 checkout](https://github.com/seikika/seikika/tree/v0.7.0), use the [matching CLI](/start/install/) to replay the packaged fixtures. Open the generated HTML file in your browser. The replay uses local sample data and needs no provider account. [Build the CLI](/start/install/#build-from-source)

```sh
seikika report examples/service-catalog --fixtures -o html --out cloudflare-report.html
```

Open **Catalog → Service → Seikika demo**, then **Production → Recent deployments**. The latest fixture deployment assigns 80% to the version beginning `aaaaaaaa` and 20% to `bbbbbbbb`. The older deployment sent 100% to `aaaaaaaa`.

![Read an 80/20 production rollout in the Seikika fixture report for service:seikika-demo](/connectors/screens/cloudflare.png)

Check the observation timestamp before using the split to explain current traffic. The replay is historical. In a live portal, refresh the target or open the Workers deployment history to see a newer rollout. An upstream error can leave the last successful observation in place.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/service-catalog) · [Workers versions and deployments](https://developers.cloudflare.com/workers/configuration/versions-and-deployments/) · [Connector overview](/connectors/cloudflare/)
