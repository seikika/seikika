---
date: 2026-11-28
pr: 169
commit: 5ccb5dcf18
---

# Cloudflare demo OpenTelemetry pipeline

Built the pinned Grafana LGTM example and used the reference portal to verify native snapshot age and ingest metrics in Prometheus. Matched a Loki request log to the same Tempo trace ID and checked that a private snapshot path was absent. The testbed now exercises gRPC and authenticated OTLP/HTTP and requires a native freshness point before any scrape. See the [operator playbook](../../npm/site/src/content/docs/operators/observability.md) for sources and diagnosis.
