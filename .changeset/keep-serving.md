---
"seikika": minor
---

A portal keeps serving through stops, outages, load and upgrades.

- An upgrade with unchanged files becomes ready without `SEIKIKA_REPLACES_POLICY`, from 0.17 and 0.19 too. If the database serves another policy, `/readyz` answers with the code `policy-not-approved` and says what to do.
- On SIGTERM the server answers every request that has arrived before it exits.
- When the database cannot answer or accepts no writes, requests get HTTP 503 with `Retry-After` in at most a few seconds. Permission checks without an answer are a 503 too; they were a 502.
- OpenFGA is started again when it ends.
- A connection whose request stops arriving is closed after 30 seconds.
- With several instances, a read waits for a change that another instance has published. It used to get a 503.
- A filter on `/v1/entities` and in the MCP tool `query` can no longer hold up other requests. One that does too much work for one entity gets HTTP 422 with the code `filter-too-expensive`. Patterns of `matches` must be literal strings, and lists written inside `all`, `exists`, `map` and `filter` hold only literals. A slow filter's page may end early with a `next_cursor`.
- Filters nest brackets at most 9 deep.
- Each instance's OpenFGA opens at most 10 database connections instead of 30. `OPENFGA_DATASTORE_MAX_OPEN_CONNS` changes that. The server warns at start when the database accepts too few.
- The database keeps the newest 500 input versions and snapshot summaries. Migration 0011 runs at the first start.
- `/metrics` reports HTTP requests, database connections, failed publications, permission decisions, action runs and connector lag. `seikika_snapshot_lag_seconds` is now 0 while nothing waits to be published, so an alert on it no longer fires on a quiet portal.
