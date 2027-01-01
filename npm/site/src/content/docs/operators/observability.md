---
title: Monitor and troubleshoot a portal
description: Use Seikika's runtime signals to triage incidents, verify recovery, and test instrumentation changes.
---

A readiness check passes, but a developer still can't open the catalog. Try the same read from outside the hosting environment. Compare its status and latency with the logs, traces and health of the services the portal depends on.

To practice, [follow a guest request through the live demo](/demo/observability/).

## Configure and verify export

Seikika emits OpenTelemetry traces, structured logs, and selected catalog metrics. Export the three signals to a Collector and keep its receiver credentials in the deployment secret store. Use TLS for cross-host export and keep the Prometheus scrape endpoint on the operator network. The [metric catalog](https://github.com/seikika/seikika/blob/main/crates/seikika-telemetry/METRIC_CATALOG.md) lists the scrape contract and units. The guest demo charts the three native OTLP ingest and snapshot instruments.

| Setting | Example or behavior |
| --- | --- |
| `SEIKIKA_TELEMETRY` | `prod` sets production defaults, including structured stderr. |
| `OTEL_SERVICE_NAME` | A stable identifier for the deployed service, such as `seikika-demo`. |
| `OTEL_EXPORTER_OTLP_PROTOCOL` | `http/protobuf` over HTTPS for the demo gateway. The SDK also supports gRPC. |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | The base Collector URL. With HTTP, the SDK appends `/v1/traces`, `/v1/metrics`, and `/v1/logs`. |
| `OTEL_EXPORTER_OTLP_HEADERS` | Secret-backed OTLP headers, such as `authorization=Bearer%20<TOKEN>`. |
| `OTEL_TRACES_SAMPLER` | Without it, `SEIKIKA_TELEMETRY=prod` traces about 10% of the requests, and other modes trace all. The portal starts a trace of its own for each request and does not continue one that its caller began. Choose a sampling policy for your traffic and retention budget. The demo samples every request at the source so a walkthrough can follow a specific request. |

After every rollout use a fresh client session and record the time, expected HTTP status, service name, matching log and span IDs, and a recent metric timestamp. Confirm a denied guest operation still fails. Check the Collector's internal telemetry separately from the dashboards it feeds. [OTLP exporter specification](https://opentelemetry.io/docs/specs/otel/protocol/exporter/) · [Collector internal telemetry](https://opentelemetry.io/docs/collector/internal-telemetry/)

## Choose what to alert on

Scrape `/metrics` from inside your network. The portal serves it on its own address and asks for no sign-in, so block that path in your proxy or load balancer. From release 0.21, `SEIKIKA_METRICS_PROMETHEUS=false` turns it off, and the path answers 404.

Up to 0.20 that variable has no effect. These series have the meaning below from release 0.20.

Release 0.19 and earlier already export `seikika_snapshot_lag_seconds`, but there it is the age of the catalog, which grows while nothing changes. Do not use the linked snapshot rule before you upgrade.

| Question | Series | Alert |
| --- | --- | --- |
| Does any instance report at all? | `seikika_snapshot_lag_seconds` is absent | `SeikikaMetricsMissing` |
| Do requests fail? | `seikika_http_request_seconds_count` by `status` and `route` | `SeikikaRequestsFail` |
| Are they slow? | `seikika_http_request_seconds_bucket` by `route` | `SeikikaReadsSlow` |
| Is the catalog behind what the connectors sent? | `seikika_snapshot_lag_seconds`, which is 0 while nothing waits | `SeikikaSnapshotLagHigh` |
| Why is it behind? | `seikika_publication_failures_total` | `SeikikaPublicationFails` |
| Does a source not answer? | `seikika_connector_failed_reads` by `connector` and `kind` | `SeikikaSourceFails` |
| Is part of a source left out, such as a file with an error? | `seikika_connector_incomplete_read` by `connector` and `kind`, which is 1 until a read is complete | `SeikikaSourceIncomplete` |
| Does the portal keep records that a source no longer reports? | `seikika_connector_held_removals` by `connector` and `kind`, from release 0.21 | `SeikikaRemovalsHeld` |
| Has a source never been read, because its connector does not start? | `seikika_connector_never_read` by `connector` and `kind`, from release 0.21 | `SeikikaSourceNeverRead` |
| Is a source read too seldom? | `seikika_connector_lag_seconds` against `seikika_connector_freshness_seconds` | `SeikikaSourceStale` |
| Did the audit log lose events? | `seikika_audit_lost_total`, in the Next edition | `SeikikaAuditLost` |
| Do writes wait for a database connection? | `seikika_postgres_connections`: `busy` equal to `limit` | `SeikikaDatabaseConnectionsFull` |

The repository has these [alert rules for Prometheus](https://github.com/seikika/seikika/tree/main/ops/alerts). Load the three files with `rule_files`, then set the thresholds from your own baseline. A route that waits on purpose, such as a connector's request for commands, has a long duration, so the latency rule leaves it out. Status 499 means that the sender gave up before the portal answered.

A kind without a `freshness` policy is read once, when the portal starts. Its lag grows for as long as the portal runs, and no alert uses it. A connector that never starts has neither lag nor failures. From release 0.21, `seikika_connector_never_read` is 1 for its kinds. `/readyz` counts such connectors under `connectors.reading`, and those that confinement refused under `connectors.refused`.

## Fix a connector that fails or falls behind

1. As a portal administrator, open **Operations**, or request `GET /v1/connectors`. `last_read` is the time of the last complete read of each record kind. From release 0.20, `failed_reads` holds the last error and the time of the next attempt.
2. If there is no error and the data is old, check [`freshness`](/operators/manifest/#main-fields) for that kind. Without it, the portal reads most sources once, when it starts.
3. If the source refused the read, check the credential, its permissions and the source's rate limit.
4. If the connector shows as **Not registered**, search the server's log for its name. A secret that is not set can stop it.

A failed read removes nothing. After a complete read, the portal removes the records that the source no longer reports. It keeps them if 90% or more of a kind's records would go, and logs `held resync deletes`.

Check the source before you act on that line. If the records are gone from the source, the connector must send a [`delete` for each one](/reference/connector-protocol/#targeted-reads-and-failures).

In 0.20 there is no command to accept a held removal, and the built-in connectors that read files cannot send a `delete`, so [put the files back and delete a few at a time](/operators/catalog-files-upkeep/#when-something-does-not-arrive). From release 0.21, an administrator can accept the removal. Open **Operations** and choose **Remove these**, or use the command:

```bash
seikika connector resync CONNECTOR --kind KIND --url "$url"
```

Replace `CONNECTOR` and `KIND`. The button removes at most the number it names. The command reads the source again, says how many records are kept, and prints the command that removes that many. If more are missing by then, it removes none. `GET /v1/connectors` lists what is kept under `held_removals`.

The portal logs to standard error at the `info` level. Set `RUST_LOG=debug` for more, and `SEIKIKA_LOG_FORMAT=json` for one JSON object per line.

## See whether people use the portal

Seikika has no usage analytics and no equivalent of Backstage's analytics API. `/metrics` counts requests by route, action runs by action and agent calls by tool. None of these identifies a person, so they do not give you a number of weekly users. The log of your access proxy can.

## Diagnose an issue

1. Record the affected journey, environment, first observed UTC time, and latest deploy or configuration change. Check traffic, error rate, latency, and saturation against the usual baseline. Separate portal availability from instrumentation availability with an independent HTTP check.
2. Pick one affected request. Open its server span, confirm the path and status, and find the log with the same trace ID. Compare successful and failed requests in the same window. Look at Cloudflare, database, or connector telemetry when a span stops at the process boundary.
3. If users are affected, declare an incident. Assign an incident commander, an operations lead to coordinate changes, and a communications lead to track status and updates. Contact the portal owner first and bring in the owner of the affected dependency when the evidence points there. Keep a UTC timeline with changes, results, and handoffs. [Google SRE incident response](https://sre.google/workbook/incident-response/) · [Google SRE monitoring](https://sre.google/sre-book/monitoring-distributed-systems/)

| Symptom | Where to look | Mitigate and verify |
| --- | --- | --- |
| The portal returns 503 or reads fail | Compare external HTTP, private `/healthz` and `/readyz`, Worker deployment events, and portal startup logs. A healthy listener with a failing readiness check points toward dependencies or the first snapshot. | Check database connections, OpenFGA, and child portal refresh errors. If the failure began with a release and its rollback is compatible with the data schema, roll back the release. Verify readiness and the original read. |
| Requests slow down or start returning 5xx | Compare request rate, error counts and latency with a healthy period. Inspect a slow or failed span and its log. Check connection utilization and saturation independently. | Reduce concurrency or use the previous healthy configuration when the evidence supports it. Confirm customer-facing latency and errors return to baseline and the dependency has headroom. |
| The catalog is stale while pages load | Check snapshot lag, ingest counters, connector errors, and whether readiness includes the expected child portals. A counter reset can indicate a process restart. | Restore the failing connector, credential, or source, and perform the supported refresh. Verify the expected entity or score as well as a newer snapshot or advancing counters. |
| All dashboard data goes quiet | Check time window, service name, and a fresh HTTP request. Inspect the portal's exporter errors, Collector accepted and refused signals, queue depth, and backend health. | Trace the missing data hop by hop. For the demo, 401 indicates a rejected token, 404 can indicate an incorrect signal URL, and 415 indicates the wrong wire format. Restore the endpoint, credential, or backend, then verify all three signals with a fresh request. |
| Logs have no linked trace | Check for trace sampling, time range, matching resource names and whether both traces and logs reach the Collector. | Reproduce on a known sampled route. Confirm the same trace and span IDs exist in both exported records, then verify the Loki-to-Tempo link. |
| Suspicious or sensitive data appears in a public view | Record the time range and signal type without copying sensitive values into incident chat. Check the source and Collector allowlist. | Remove public access, rotate any exposed credentials, and purge affected data under your retention policy. Restore guest access after privacy and permission checks pass. |

[OpenTelemetry troubleshooting](https://opentelemetry.io/docs/collector/troubleshooting/) · [OpenTelemetry handling sensitive data](https://opentelemetry.io/docs/security/handling-sensitive-data/)

## Make recovery repeatable

- Set availability and latency objectives for real user journeys. Page on meaningful budget burn with a named owner and a mitigation path. Track freshness and collector drops as supporting signals. Keep notification delivery and external health checks independent of the system they monitor. [Google SRE alerting on SLOs](https://sre.google/workbook/alerting-on-slos/)
- Before a release, validate in a preview with representative traffic. Compare its error rate and duration against the stable build, record the last healthy deployment, and confirm whether schema changes permit a rollback. Keep private operator telemetry separate from intentionally public demo data. [Google SRE canarying releases](https://sre.google/workbook/canarying-releases/) · [AWS operational readiness reviews](https://docs.aws.amazon.com/wellarchitected/latest/framework/ops05-bp04.html)
- Keep known recovery procedures and diagnostic playbooks in version control. Review and rehearse them when the hosting topology, dependencies, or on-call ownership changes. For a production Collector, size its sending queue for expected outages and use persistent buffering where signal loss matters. Test your restore process. [AWS playbooks](https://docs.aws.amazon.com/wellarchitected/latest/framework/ops_ready_to_support_use_playbooks.html) · [OpenTelemetry Collector resiliency](https://opentelemetry.io/docs/collector/resiliency/)
- Close the incident after the original user journey, telemetry, and key dependencies recover. Write a blameless timeline with impact, contributing conditions, and actions with owners. Add a regression reproduction to the [OpenTelemetry testbed](https://github.com/seikika/seikika/tree/main/experiments/otel-testbed) for transport, export, or correlation failures. [Google SRE postmortem culture](https://sre.google/workbook/postmortem-culture/)
