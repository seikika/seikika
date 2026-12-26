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
- A read that reaches an instance before its first catalog is loaded waits up to 5 seconds for it.
- When the database host is lost, work that waits for an answer from it ends within seconds, so the portal goes on as soon as another host takes over. A database that only stalls for a few seconds interrupts nothing. Reads and catalog changes need fewer round trips to the database, also when two instances publish at the same time.
- When Postgres does not confirm changes because its synchronous standby is away, reads go on and a change, an action or an approval gets HTTP 503 within about 30 seconds. A batch from a connector also gets an answer in that time on a portal with one instance. Changes that waited could take all database connections of an instance, and its reads failed with them. Each instance keeps 2 more connections for reads.
- When the portal cannot confirm that an action was stored, the error names its run, so you can look before you try again. So does the error for a confirm token that was already used.
- With several instances, all of them start on a change at the same time. Reads that arrive during a change wait about half as long. Each instance asks the database for changes ten times a second instead of once.
- `/metrics` has `seikika_connector_failed_reads` and `seikika_connector_freshness_seconds` for each source. `ops/alerts` has rules for failing and slow requests, failed publications, sources that fail or are read too seldom, a full connection pool and missing metrics. Requests whose sender gave up are counted with status 499.
- When a built-in connector's process ends, its successor reads the kinds without a `freshness` policy again. A full read that fails is tried again until one succeeds.
- A record that is too large for a connector's frame is left out with a warning, and the other records arrive. NUL characters in a connector's message are replaced, and a record whose id is longer than 2,000 bytes is quarantined.
- Blocks in documentation pages take memory in proportion to the page.
- A panel or workload rule that reads a field of a `kindExtensions` namespace is withheld from callers who may not read every field of that namespace.
- `/v1/views/home` counts only the entities that the caller may see.
- A search that races a catalog change starts again at once. It could take over 10 seconds.
- An instance stays ready while the catalog keeps changing, as long as it keeps publishing.
- A text search in `/v1/entities` compares a title only for callers who may read it.
- A filter on `/v1/entities` and in the MCP tool `query` can no longer hold up other requests. One that does too much work for one entity gets HTTP 422 with the code `filter-too-expensive`. Patterns of `matches` must be literal strings, and lists written inside `all`, `exists`, `map` and `filter` hold only literals. A slow filter's page may end early with a `next_cursor`.
- Filters nest brackets at most 9 deep.
- A caller who sends many costly filters at once waits for their own, and gets HTTP 429 with the code `too-many-filters` and `Retry-After` when too many wait. The same holds for `/v1/search`, `/v1/docs`, tool panels, graphs, scorecards, campaigns, collections and the reads under `/v1/views/`.
- One person uses at most 4 of the 8 live reads that an instance runs at once. That it was busy is no longer repeated to later readers of a panel.
- A stored panel reads at most 5,000 records and says when there are more.
- A team's panels and `/v1/views/home` leave out entities whose owner the caller may not see.
- The Rust SDK sends a remote connector's large result in several requests, and `/v1/ingest` accepts a batch of up to 8 MiB instead of 2 MiB.
- With the `backstage` setting, what one repository's `Location` names on GitHub can no longer fail the read of the other repositories. The connector keeps at most 64 MiB of descriptor files for each repository, and a repository without commits counts as empty.
- Each instance's OpenFGA opens at most 10 database connections instead of 30. `OPENFGA_DATASTORE_MAX_OPEN_CONNS` changes that. The server warns at start when the database accepts too few.
- The database keeps the newest 500 input versions and snapshot summaries. Migration 0011 runs at the first start.
- `/metrics` reports HTTP requests, database connections, failed publications, permission decisions, action runs and connector lag. `seikika_snapshot_lag_seconds` is now 0 while nothing waits to be published, so an alert on it no longer fires on a quiet portal.
