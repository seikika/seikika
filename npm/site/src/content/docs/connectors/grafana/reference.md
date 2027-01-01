---
title: Grafana connector configuration
description: Settings, defaults, permissions and operating limits for the Grafana connector.
sidebar:
  label: Configuration
  order: 2
---

In `seikika.yaml`, find the entry for this connector and put these settings under `config`.

[Connector overview](/connectors/grafana/) · [Worked example](/connectors/grafana/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `url` | Required with targets | HTTP(S) base reachable from Seikika. Without targets the internal default is `http://127.0.0.1:3000`. |
| `publicUrl` | Same as `url` | Browser-facing Grafana base for dashboard links. Base URLs accept a path and exclude query strings, fragments and credentials. |
| `token` | Omitted | Secret-backed bearer token for dashboard reads and data source queries if Grafana requires authentication. |
| `datasourceUid` | Required with targets | UID of the Prometheus data source in Grafana. |
| `targets` | `{}` | Map of `<service>@<environment>` to query settings. Each side of the key uses lowercase letters, digits and hyphens. |
| `targets.*.serviceName` | Required string | The service name substituted into each query. Match the environment’s declared telemetry identity. |
| `targets.*.dashboardUid` | Required UID | Dashboard to link. The service catalog also checks this UID against inventory. |
| `targets.*.metrics` | Required list, 1–12 | One instant query per entry. |
| `metrics[].id` | Required UID | Unique within this target. UIDs use 1–40 letters, digits, underscores or hyphens. |
| `metrics[].label` | Required nonblank string | Name displayed on the service page. |
| `metrics[].unit` | Required string | Display unit, such as `s` or `records`. |
| `metrics[].expr` | Required PromQL | Include the unquoted `{{service}}` placeholder and optionally `{{environment}}`. Return a single numeric sample. |

## Configure the collector

Pass this object under the service catalog package’s `with.grafana`. In a standalone manifest it belongs under `builtin:grafana`’s `config`, with `runtime: in-image` and `records: [grafana-observation]`. Replace the host, data source and dashboard UIDs to match your Grafana installation.

```yaml
url: https://grafana.example.org
token: ${env:GRAFANA_TOKEN}
datasourceUid: prometheus
targets:
  seikika-demo@production:
    serviceName: seikika-demo
    dashboardUid: seikika-runtime
    metrics:
      - id: snapshot-lag
        label: Snapshot lag
        unit: s
        expr: 'max(seikika_snapshot_lag_seconds{service_name={{service}}})'
```

A `grafana-observation` includes the target, service name, dashboard UID and link, observation time and each metric’s status and value. Empty series produce `no-data`. A query error or multiple samples can produce `unavailable`. Check the query in Grafana and aggregate to a single sample. If only the link is missing, check the dashboard UID. If the token cannot read a dashboard, the whole read fails with `Grafana dashboard returned HTTP 403`. [Grafana data source API](https://grafana.com/docs/grafana/latest/developer-resources/api-reference/http-api/api-legacy/data_source/) · [Prometheus query basics](https://prometheus.io/docs/prometheus/latest/querying/basics/)

## Check the dashboard for a handoff

On the Service page, open the environment and follow **Open Grafana dashboard**. The connector looks up the configured UID before building the link from `publicUrl`. If the lookup returns 404, the link is absent and the metric queries can still succeed. Confirm the UID in the inventory and in Grafana before sending the dashboard to the next on-call engineer. The recipient needs their own Grafana access. [Service catalog test fixture](https://github.com/seikika/seikika/tree/main/packages/service-catalog/tests)

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-grafana/src) · [Portal manifest](/operators/manifest/)
