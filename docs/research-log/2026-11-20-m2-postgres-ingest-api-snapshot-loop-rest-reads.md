---
date: 2026-11-20
commit: a418b99394
---

# M2: Postgres, ingest API, snapshot loop, REST reads

**Context:** `scripts/m2-acceptance.sh`, Postgres 16.15

Fixtures pushed through `POST /v1/ingest` (+ native values through `PUT …/native/…`) give **byte-identical** outputs to M1 (`GET /v1/ops/derived`); a delete is invisible at `min_snapshot=N` and the restore visible at `N+1`; after a restart the snapshot id (`6.7923bd208160`) and outputs are unchanged; the publisher wrote all 22 derived tuples to `seikika.derived_tuples`. `crates/seikika-api/tests/api.rs` covers A5 (CEL filter), projection, pagination, native-field rules and problem responses with the in-memory store
