---
date: 2026-11-22
pr: 45
commit: c81177bfa3
---

# OTel local testbed

**Context:** `experiments/otel-testbed`, otelcol-contrib 0.142.0

`scripts/score.sh` against `seikika serve --fixtures` with `OTEL_EXPORTER_OTLP_ENDPOINT`: resource `service.name=seikika`, `http.server.request` spans, OTLP file metrics `seikika_snapshot_lag_seconds` + `seikika_ingest_records_total`, JSON stderr `trace_id` matching an exported span, `/metrics` catalog types. CI job `otel-testbed`. No SaaS backends.
