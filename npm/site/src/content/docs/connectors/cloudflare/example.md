---
title: Worked example — Read an 80/20 production rollout
description: "An on-call engineer sees two Worker versions during a release."
sidebar:
  label: Worked example
  order: 3
---

An incident starts during a Worker rollout. Two versions are live. Before you attribute the incident to the new version, find out how much traffic Cloudflare assigned to each one.

## What the operator connects

The operator declares the production environment and its Worker, `seikika`. The Cloudflare connector reads the Worker selected by `seikika-demo@production`. The service catalog package checks the observed Worker name against the declaration before showing its history. [Configuration reference](/connectors/cloudflare/reference/)

## Read the result

[Install Seikika](/start/install/) and run this command from the root of the Seikika source checkout. It builds an HTML report from local samples, so you can follow along without a provider account.

```sh
seikika report examples/service-catalog --fixtures -o html --out cloudflare-report.html
```

Open **Catalog → Service → Seikika demo**, then **Production → Recent deployments**. The latest fixture deployment assigns 80% to the version beginning `aaaaaaaa` and 20% to `bbbbbbbb`. The older deployment sent 100% to `aaaaaaaa`.

![Read an 80/20 production rollout in the Seikika fixture report for service:seikika-demo](/connectors/screens/cloudflare.png)

Check the observation timestamp before using the split to explain current traffic. The replay is historical. In a live portal, refresh the target or open the Workers deployment history to see a newer rollout. An upstream error can leave the last successful observation in place.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/service-catalog) · [Workers versions and deployments](https://developers.cloudflare.com/workers/configuration/versions-and-deployments/) · [Connector overview](/connectors/cloudflare/)
