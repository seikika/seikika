---
title: Worked example — Distinguish zero from missing telemetry
description: "A service owner sees a quiet dashboard during a rollout."
sidebar:
  label: Worked example
  order: 3
---

A service owner sees a quiet dashboard during a rollout. Did the collector measure zero records, or did the query return no series? Those outcomes call for different next steps.

## What the operator connects

The operator selects a Prometheus data source, a dashboard and a small set of instant queries. Both the configured service name and dashboard UID must match the declared environment. Each result carries its own status, unit and value. [Configuration reference](/connectors/grafana/reference/)

## Read the result

From the root of the [v0.7.0 checkout](https://github.com/seikika/seikika/tree/v0.7.0), use the [matching CLI](/start/install/) to replay the packaged fixtures. Open the generated HTML file in your browser. The replay uses local sample data and needs no provider account. [Build the CLI](/start/install/#build-from-source)

```sh
seikika report examples/service-catalog --fixtures -o html --out grafana-report.html
```

Open **Catalog → Service → Seikika demo**, then **Production → Grafana metrics**. The screenshot shows the fixture at collection time. Snapshot lag is **12.5 s**, the absent series shows **No data**, and the measured zero shows **0 records**. Replaying this historical report today shows a stale notice. Inspect the ServiceEnvironment entity’s `metrics` field for the recorded samples.

![Distinguish zero from missing telemetry in the Seikika fixture report for service:seikika-demo](/connectors/screens/grafana.png)

For a missing series, follow **Open Grafana dashboard** and check the selected service and environment labels. A zero is a measured result. A query that returns multiple samples needs aggregation before the portal can display one value.

[Fixture and manifest](https://github.com/seikika/seikika/tree/main/examples/service-catalog) · [Grafana Prometheus queries](https://grafana.com/docs/grafana/latest/datasources/prometheus/query-editor/) · [Connector overview](/connectors/grafana/)
