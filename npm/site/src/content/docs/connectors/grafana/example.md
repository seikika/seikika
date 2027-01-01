---
title: Worked example — Distinguish zero from missing telemetry
description: "A service owner sees a quiet dashboard during a rollout."
sidebar:
  label: Worked example
  order: 3
---

The dashboard goes quiet during a rollout. Did the collector measure zero records, or did the query return no series?

## What the operator connects

The operator selects a Prometheus data source, a dashboard and a small set of instant queries. Both the configured service name and dashboard UID must match the declared environment. Each result carries its own status, unit and value. [Configuration reference](/connectors/grafana/reference/)

## Read the result

[Install Seikika](/start/install/) and run this command from the root of the Seikika source checkout. It builds an HTML report from local samples, so you can follow along without a provider account.

```sh
seikika report examples/service-catalog --fixtures -o html --out grafana-report.html
```

Open **Catalog → Service → Seikika demo**, then **Production → Grafana metrics**. The screenshot shows the fixture at collection time. Snapshot lag is **12.5 s**, the absent series shows **No data**, and the measured zero shows **0 records**. Replaying this historical report today shows a stale notice. Inspect the ServiceEnvironment entity’s `metrics` field for the recorded samples.

![Distinguish zero from missing telemetry in the Seikika fixture report for service:seikika-demo](/connectors/screens/grafana.png)

For a missing series, follow **Open Grafana dashboard** and check the selected service and environment labels. A zero is a measured result. A query that returns multiple samples needs aggregation before the portal can display one value.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/service-catalog) · [Grafana Prometheus queries](https://grafana.com/docs/grafana/latest/datasources/prometheus/query-editor/) · [Connector overview](/connectors/grafana/)
