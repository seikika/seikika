---
date: 2026-12-08
commit: 3ffa8f36c50d2793c4d2b5692f67606eaf7f29ce
---

# Local-first catalog sync alternatives

**A browser-side catalog fits Seikika as a read-only projection.** Start with
a small first-view payload, conditional caching, and a worker that can group
and search the data already downloaded. PowerSync is the strongest candidate
here for a durable SQLite replica with selective sync, and Electric is the
strongest comparison for a cacheable HTTP read stream. Use the same catalog
projection and browser query workload in all three arms. Choose a server
component after measuring what the simpler HTTP path leaves on the table.
[Initiative handoff](2026-12-08-federation-performance-initiative-handoff.md)

A browser sync engine addresses the last mile. The current federation ceiling
is an upstream transfer of a nested child report. Replacing that payload with
partitioned publications or incremental changes requires its own work. The
PostgreSQL snapshot loop is a third independent path. Each can advance without
a decision on the others.
[Federation diagram and measurements](../../experiments/federation-load/evidence/2026-12-08/federation-bandwidth.md)

## What the measurements justify

| Observed in Seikika | Consequence for an evaluation |
| --- | --- |
| The live browser consumed a **13.93 MiB** root report at 1,024 rows. At 1,536 rows the report was **20.79 MiB**, grid ready was **1.20 s**, and median Lighthouse was **63**. | The first view needs a smaller payload. Measure browser startup, parsing and grouping separately. Local persistence mainly earns its keep on repeat visits, intermittent networks and deltas. |
| Root rejected Division's nested publication at **1,584 rows** under the **16 MiB per-source** limit. In that same run, Primary's publication fit at **15.98 MiB**. | Test chunks or deltas between portals before composition. Authenticated browser sync at Root inherits whatever Root has successfully received. |
| The direct PostgreSQL sweep streamed **4.68 GB** in **25–26 s** at 524,288 rows. Four indexed-read clients achieved **44,365 TPS**. | Keep targeted detail requests viable. Measure snapshot re-read and derivation under mutations as separate costs. |
| Vue already groups, sorts and renders catalog rows locally from the report. An explicit live CEL filter can fetch matching IDs from the server, fenced to the current snapshot. | A local database may help time to first data, cache reuse and off-main-thread work. Its marginal value over the current in-memory grid needs measurement. |
| In the longer run at 1,536 rows, Probe moved from **7.4 ms** idle to **106.7 ms** p95 under a heavier Service filter. The shorter follow-up showed variability. | Compare the same searches and filters on the same authorized subset. Track small-query p95 independently of requests per second. |

Sources for the table are the [browser sweep](2026-12-08-federated-catalog-capacity-on-postgresql.md),
[direct PostgreSQL sweep](2026-12-08-postgresql-catalog-capacity.md),
[Vue catalog collection](../../npm/report-ui/src/views/CatalogKindCollection.vue#L43), and
[live filter request](../../npm/ui/src/components/PortalApp.vue#L57).
Static Lighthouse, WAN transfers and vendor integration performance remain open.

## A projection both browser paths can use

```mermaid
flowchart LR
    Inputs["Portal inputs and accepted child publications"] --> Snapshot["Published catalog and policy revision"]
    Snapshot --> Project["Server-authorized catalog projection"]
    Project --> HTTP["Scoped HTTP snapshot and deltas"]
    Project --> Sync["Optional PostgreSQL read-model tables and sync service"]
    HTTP --> Browser["Browser worker and bounded local cache"]
    Sync --> Browser
    Browser --> Grid["Vue grid, filtering, grouping and search"]
    Grid -.-> Detail["Existing authorized detail and action APIs"]
    Snapshot --> Build["Public report build and versioned static assets"]
```

The current store persists raw connector records, native values, snapshot
metadata and authorization tuples. The published derived catalog lives in the
server snapshot. A logical replication stream therefore needs new projection
tables if it is to deliver the catalog. Republishing raw records would bypass
the derived entities, aliases, redaction and source-audience rules that the
browser expects. PostgreSQL logical publications operate on tables. Design the
CDC-facing schema as an output of the portal and restrict the replication
publication and credentials to that output.
[Store schema](../../crates/seikika-store/migrations/0001_inputs.sql) ·
[Published state](../../crates/seikika-api/src/state.rs#L15) ·
[PostgreSQL logical publications](https://www.postgresql.org/docs/16/logical-replication-publication.html)

- **Split rows by use.** The first slice can contain the entity ID, kind,
  display name, source, sort/search keys, commonly used group fields and
  approved summaries. Fetch wide field groups, evidence and related details
  on demand. Keep source-qualified IDs, aliases and provenance stable. The
  client can compute exact group totals only for a complete slice. Partial
  views need an explicit completeness marker or server-provided totals.
- **Keep visibility authoritative.** Prepare data through the same entity,
  facet and child-audience checks used by live reads. Include a policy or
  entitlement revision in the scope. A filter in a client query determines
  its interest. Server authorization determines which bytes can be sent.
  Two users can share a cache slice when they are entitled to the same bytes.
  An omitted field, an empty value and a redacted field have distinct meaning.
- **Carry a consistent cursor.** Identify a slice by portal, authorized scope
  and projection version. A bootstrap carries a snapshot identity,
  relevant child versions, completeness and a resume cursor. Apply upserts,
  removals and revision changes atomically in the browser. Handle duplicate
  batches and cursor expiry by replay or a clean bootstrap. Gate publication of
  the client view on a coherent snapshot, including projected permissions.
- **Bound private persistence.** Scope browser databases and in-memory caches
  to portal, principal and entitlement revision. On a permission change or
  logout, stop the feed, invalidate the visible state and purge that client
  scope. Exercise second tabs, disconnected tabs, expired sessions, shared
  devices and browser eviction. Cache-origin isolation and the trust model for
  scripts and extensions also belong in this review. Revocation can stop future delivery and hide
  cached views when the client learns of the change. A delivered copy may be
  retained outside the app. Decide explicitly which private fields may be
  available offline and use online detail reads for the others.
- **Keep actions on the existing server path.** Grid reads can go local.
  Approval, execution, permission evaluation and native writes continue
  through the current APIs. This first slice needs no bidirectional conflict
  protocol or background action replay.
- **Keep static delivery compatible.** Publish public, immutable assets by
  version and separate a small entry manifest from chunk bodies. A static
  browser can reuse safe cached chunks across releases. Astro path routing
  already shares one `data.json` asset across pages. Chunking that asset would
  be a separately measured improvement.

[Report facet and audience enforcement](../../crates/seikika-api/src/report.rs#L710) ·
[Parent and child access rules](../../docs/design/federated-storage.md#6-permissions-over-the-graph) ·
[Current static delivery](../../npm/report-ui/README.md) ·
[Browser storage and eviction](https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria)

## Leading options

| Approach | Data movement and browser capability | Costs and fit for Seikika | Primary sources |
| --- | --- | --- | --- |
| **Scoped HTTP + existing Vue grid** | Bootstrap with projected fields and child summaries. Use validators, private HTTP cache and on-demand detail. Add a worker, then IndexedDB or immutable chunks if measurements justify it. A cursor feed can come later. | Lowest infrastructure cost and broadest store compatibility. Seikika owns projection, cache scope and freshness. Durable delta replay introduces an event log, retention, tombstones and resets if built in-house. This is the control arm. | [HTTP caching](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/Caching) · [Current ETag and summary behavior](../../docs/design/federated-storage.md#5-publication-and-transports) |
| **PowerSync + Web SDK** | Logical replication from selected PostgreSQL tables, SQL-like Sync Streams, and durable SQLite in the browser. Stream subscriptions can be on demand. Rows and columns can be projected and authorized against claims and replicated ACL facts. SQLite can run local relational queries and watch results. | Best fit when durable partial replicas and local SQL are product requirements. Adds a projection writer, token issuer, sync configuration, service and bucket persistence. Choose browser VFS deliberately and test Safari, private mode and tab behavior. Its write queue can stay unused. | [Architecture](https://docs.powersync.com/architecture/architecture-overview.md) · [Sync Streams](https://docs.powersync.com/sync/streams/overview.md) · [Web storage](https://docs.powersync.com/client-sdks/reference/javascript-web-storage.md) |
| **Electric Shapes + TanStack DB** | PostgreSQL changes become offset-based HTTP shape streams. Shapes select rows and columns and can progressively load subsets. TanStack DB provides local live queries and Vue bindings. Its documented browser SQLite persistence can save collections and supported adapter metadata in OPFS. | Best comparison when HTTP reuse, scoped delivery and an existing Rust HTTP authorization boundary matter. Adds projection tables, a Sync service and a trusted shape proxy or gatekeeper. Make cache sharing explicit. Measure persistence and resume with the exact adapter version. | [Shapes](https://electric.ax/docs/sync/guides/shapes.md) · [HTTP](https://electric.ax/docs/sync/api/http.md) · [Auth](https://electric.ax/docs/sync/guides/auth.md) · [Vue](https://tanstack.com/db/latest/docs/framework/vue/overview) · [Persistence](https://raw.githubusercontent.com/TanStack/db/main/docs/guides/sqlite-persistence.md) |
| **Zero** | Query-driven sync through `zero-cache`. PostgreSQL feeds its server-side SQLite replica and the client keeps query-driven subsets. Named server queries provide a point for authorization. Local ZQL can query hydrated data. | Attractive if many distinct joins and subscriptions become a core feature. Adds query definitions in TypeScript, a service, local-cache integration and CVR/change storage. Official docs emphasize React and Solid alongside low-level APIs. The status page lists column permissions as planned, so use pre-redacted tables and verify the selected version. | [Queries](https://zero.rocicorp.dev/docs/queries) · [Authorization](https://zero.rocicorp.dev/docs/auth) · [Deployment](https://zero.rocicorp.dev/docs/self-host) · [Status](https://zero.rocicorp.dev/docs/status) |
| **RxDB over a Seikika feed** | Local reactive documents. Its replication API accepts checkpointed pull batches and a change stream or invalidation signal. A read-only replication can omit the push handler. IndexedDB and premium OPFS options are documented. | Useful if Seikika should own the existing HTTP feed and avoid CDC. RxDB handles much of the client replication loop. Seikika still owns the ordered server cursor, deletion history, per-scope removals and authorization. Document model is a better match for flat records than multi-table local SQL. | [RxDB replication](https://rxdb.info/replication.html) · [OPFS and premium boundary](https://rxdb.info/rx-storage-opfs.html) |
| **Dexie or TanStack DB on normal HTTP** | Dexie wraps IndexedDB. TanStack DB can normalize API data, run reactive queries and persist collections independently of a sync vendor. Use validators or invalidate and refetch compact slices. | Good first experiment for a small catalog or cache reuse. Medium client lifecycle cost with persistent storage, low infrastructure cost. Dexie Cloud adds a second authorized sync store with its own realm and member model. | [Dexie](https://github.com/dexie/Dexie.js) · [Dexie Cloud access](https://dexie.org/cloud/docs/access-control) · [TanStack DB](https://github.com/TanStack/db) · [Query collections](https://raw.githubusercontent.com/TanStack/db/main/docs/collections/query-collection.md) |

### PowerSync details that affect the decision

- The Web SDK documents IndexedDB and multiple OPFS VFS choices. Its
  recommended automatic selector can fall back to memory, and its current
  Safari guidance points to `OPFSCoopSyncVFS`. A prototype needs to measure
  actual persistence across reloads and tab handoff on the supported
  browser matrix. PowerSync has a Nuxt integration. TanStack also publishes
  a PowerSync SQLite collection that can be paired with its Vue bindings.
  Start with a direct SQL adapter if layering a second client store would
  obscure browser memory and performance comparisons.
  [PowerSync Web VFS](https://docs.powersync.com/client-sdks/reference/javascript-web-storage.md) ·
  [Nuxt](https://docs.powersync.com/client-sdks/frameworks/nuxt.md) ·
  [PowerSync collection](https://raw.githubusercontent.com/TanStack/db/main/docs/collections/powersync-collection.md)
- Trusted auth claims and replicated ACL facts can constrain a requested
  tenant, scope or slice. Client subscription parameters express selection.
  Keep sensitive fields in separate approved projections so changes to a
  facet can remove a whole slice or row. Measure the number of distinct
  visibility scopes and replicated memberships. A bucket per entity or
  per user × entity can multiply work. PowerSync Cloud's documented defaults
  include **1,000 unique buckets and 1,000 lookup results before
  deduplication per connection**, and a **15 MB per-row** limit.
  These units differ from Seikika's **16 MiB per-publication** limit.
  [Parameter rules](https://docs.powersync.com/sync/streams/parameters.md) ·
  [Bucket counting](https://docs.powersync.com/sync/streams/bucket-count.md) ·
  [Service limits](https://docs.powersync.com/resources/performance-and-limits.md)
- Keep the logical publication limited to the projection. Monitor replication
  lag, retained WAL volume and disk headroom, connection/reconnect storms,
  bucket fan-out, and initial replication after a schema or stream change.
  PowerSync documents a second slot while rolling out a new stream
  configuration. Loss of bucket storage can require rebuilding it and
  resyncing clients. Validate the hosted PostgreSQL permissions, slot
  retention, failover and restore behavior before a production decision.
  [Source setup](https://docs.powersync.com/configuration/source-db/setup.md) ·
  [Postgres maintenance](https://docs.powersync.com/configuration/source-db/postgres-maintenance.md) ·
  [Deployment](https://docs.powersync.com/maintenance-ops/self-hosting/deployment-architecture.md)

### Electric and Zero trade-offs

Electric makes the scope boundary a web resource. A Seikika proxy can
authorize and set table, parameters and column projection, then stream the
result. Shape identity and offsets can make shared reads cacheable when the
data is safe to share. On a scope change or a server-directed refetch, discard
the old local shape under the application policy. Recent docs describe
subqueries and progressive subsets. Throughput depends on filter shape and
fan-out, so test membership changes and many distinct scopes with the chosen
release. A single browser collection may need to combine several Shapes
consistently. Preserve a portal revision marker in the composed view.
[Electric shape scopes](https://electric.ax/docs/sync/guides/shapes.md) ·
[Electric security](https://electric.ax/docs/sync/guides/security.md) ·
[Electric client](https://electric.ax/docs/sync/api/clients/typescript.md)

Zero's named queries can express demand at a finer granularity than a manually
chosen catalog slice. This is useful if query diversity dominates. Check
whether its application query layer fits a Rust portal with Vue, how its
server-side query and authorization hooks react to external OpenFGA changes,
and how much data is actually hydrated for grouping and search. The upstream
PostgreSQL database, change storage, CVR storage and replica files each need
an operating plan. Zero's docs mark the core generally available and
Apache-2.0. Hosted availability, quote and supported deployment shape need
to be confirmed for a concrete purchase.
[Zero status](https://zero.rocicorp.dev/docs/status) ·
[Zero deployment settings](https://zero.rocicorp.dev/docs/zero-cache-config) ·
[Zero licensing](https://zero.rocicorp.dev/docs/open-source)

## Adjacent approaches

| Family | Where it could help | Why it is outside the initial comparison | Primary sources |
| --- | --- | --- | --- |
| **SQLite WASM, PGlite, DuckDB-Wasm + Arrow/Parquet** | SQLite for indexed interactive reads, PGlite for PostgreSQL-like SQL, DuckDB for columnar scans and high-cardinality aggregate exploration. Parquet assets can support projection and range reads depending on host and client. | These are query or storage engines. Auth, cache invalidation and differential delivery still need a protocol. Test worker startup, JS/WASM download, browser memory, OPFS compatibility and whether file range reads translate to fewer transferred bytes. PGlite's documented IndexedDB filesystem loads database files into memory on startup. | [SQLite WASM](https://sqlite.org/wasm/doc/trunk/persistence.md) · [PGlite filesystems](https://pglite.dev/docs/filesystems) · [DuckDB-Wasm](https://duckdb.org/docs/stable/clients/wasm/overview.html) · [Parquet](https://duckdb.org/docs/stable/data/parquet/overview.html) |
| **TanStack Query, Apollo, HTTP Cache API and Service Workers** | Useful for cached detail requests, stale/revalidate behavior and immutable browser assets. Apollo adds GraphQL normalized objects when a GraphQL API is already present. | Request caching avoids repeat transfer but a bulky initial payload still crosses the network. Multi-dimensional queries of a complete local subset need a client query layer or specialized worker. Private cache invalidation remains an application concern. | [TanStack Query Vue](https://tanstack.com/query/latest/docs/framework/vue/guides/important-defaults) · [Apollo cache](https://www.apollographql.com/docs/react/caching/overview) · [Cache API](https://developer.mozilla.org/en-US/docs/Web/API/Cache) |
| **Supabase Realtime, SSE and Durable Streams** | Lightweight revision notifications, or a reusable ordered transport for replay of scoped changes. Electric's Durable Streams offers offset-based transport separately from Postgres Shapes. | A notification still needs a bulk bootstrap and reconnect recovery. An event transport needs an authorized projection and browser materialization. Consider it independently for parent-to-parent or browser delivery. | [Supabase Postgres Changes](https://supabase.com/docs/guides/realtime/postgres-changes) · [SSE](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events/Using_server-sent_events) · [Durable Streams](https://github.com/durable-streams/durable-streams) |
| **Firestore, CouchDB/PouchDB, InstantDB, Convex and Triplit** | Existing hosted or self-managed data models with reactivity or replication. Firestore's browser persistence is opt-in. CouchDB/PouchDB replicates documents. InstantDB and Convex expose their own authorization or function model. | Each introduces a separate serving model and another mapping from Seikika's PostgreSQL and authorization. Prefer when that store is already a deployment requirement. Triplit's public source advertises local queries and sync. Its docs URL returned HTTP 410 during this review, so support status needs verification. | [Firestore offline](https://firebase.google.com/docs/firestore/manage-data/enable-offline) · [CouchDB](https://docs.couchdb.org/en/stable/replication/intro.html) · [PouchDB](https://pouchdb.com/guides/replication.html) · [Instant permissions](https://www.instantdb.com/docs/permissions) · [Convex queries](https://docs.convex.dev/functions/query-functions) · [Triplit](https://github.com/aspen-cloud/triplit) |
| **LiveStore, Yjs, Automerge, Jazz, Evolu and Ditto** | Local collaborative state, event sourcing, CRDT document changes, or edge sync. LiveStore uses reactive SQLite with event materializers. These are worth revisiting for collaboratively edited views or peer/offline products. | The catalog is an authoritative server projection, with audited writes. Multi-writer merge policies and client event histories add complexity to this read path. Check licensing, deployment support and browser stability if the scope changes. | [LiveStore](https://livestore.dev/) · [Yjs](https://docs.yjs.dev/) · [Automerge](https://automerge.org/docs/hello/) · [Jazz](https://github.com/garden-co/jazz) · [Evolu](https://www.evolu.dev/docs) · [Ditto](https://docs.ditto.live/home/introduction) |
| **Replicache, Atlas Device Sync, WatermelonDB and Amplify DataStore** | Useful reference patterns for pull/push synchronization, local caching and offline mutation. | Replicache is in maintenance mode with the maintainer focusing on Zero. Atlas Device Sync has reached end of life. WatermelonDB and Amplify DataStore are most relevant when their mobile or managed backend ecosystem is already a requirement. | [Replicache status](https://replicache.dev/) · [Atlas deprecations](https://www.mongodb.com/docs/atlas/app-services/deprecation/) · [WatermelonDB](https://github.com/Nozbe/WatermelonDB) · [Amplify DataStore](https://docs.amplify.aws/gen1/javascript/build-a-backend/more-features/datastore/) |

## Build and maintenance cost

These are work packages and recurring cost drivers. Plan staffing against
the measured prototype and deployment target.

| Work package | Implementation and ongoing obligations | Relative scope |
| --- | --- | --- |
| Authorized read projection | Stable entity keys, facets, source provenance, policy revision, projection versioning, removal protocol and migration parity. Track CPU/Db work for changed data and redeploys. | **Large and common** across selective approaches. This is the highest-risk integration. |
| Lightweight HTTP and static reuse | New scoped read API or chunk manifest, first-view adapter, existing reports as fallback, conditional reads and on-demand details. Maintain cache keys, stale-state behavior and availability parity. | **Medium** with scoped snapshots. **Higher** when Seikika owns a retained delta protocol. |
| Managed PowerSync or Electric | Logical publication, roles/credentials, managed sync config, token issuer or proxy, client adapter, WAL alarms and uptime fallback. Capacity review for tenancy, audience fan-out, rebootstrap and environment onboarding. | **Medium additional integration**, plus external service, support, vendor upgrades and platform dependencies. |
| Self-host PowerSync, Electric or Zero | Provision, observe, upgrade, back up and recover a sync deployment. Test loss of a slot, replica/store failure, client reset, schema evolution, network partitions, slow readers and fan-out. | **High recurring operational scope**. Keep this outside the standard one-container deployment until justified. |
| Local durable cache and query worker | Cache migration/reset, browser storage mode, cross-tab state, account switch, worker lifecycle, permission revocation, eviction, usage budget, fallback and browser compatibility. Track bundle size, local storage and CPU. | **Medium to high** for any durable client option. |
| Bidirectional or offline writes | Server action correctness and approvals, offline mutation queue, idempotency, conflict rules and policy changes while offline. | **Separate high-scope initiative**. The read-only proposal keeps the current command and action path. |

PowerSync's published self-host starting setup is one unified service, one
bucket store and TLS termination. Its HA guidance separates the roles and
recommends at least two API containers and two replication processes for
failover. The published starting sizes total **6 vCPU and 12 GiB** across
those four containers before source PostgreSQL, bucket storage and network
infrastructure. Postgres bucket storage uses storage version 2. The vendor
recommends MongoDB storage for higher-scale cases and documents optional S3
with the MongoDB-backed version 4. This is vendor sizing guidance. Measure a
representative fleet before using it to budget infrastructure.
[PowerSync deployment guidance](https://docs.powersync.com/maintenance-ops/self-hosting/deployment-architecture.md)

| Option | Public pricing observations on 2026-12-08 | Include in a comparison |
| --- | --- | --- |
| **PowerSync Cloud** | Pro advertised from **US$49/month**, with **30 GB synced/month**, **10 GB hosted**, and **1,000 peak concurrent clients** included. Listed Pro overages are US$1 per extra GB synced or hosted and US$30 per extra 1,000 peak clients, subject to plan caps. Open Edition server and SDK source is available. Enterprise self-host is separately licensed. | Measure peak tabs/connections, cold and reset bytes, ongoing deltas, bucket storage duplication and support needs. [Pricing](https://powersync.com/pricing) · [Open-source editions](https://powersync.com/open-source) |
| **Electric Cloud** | PAYG advertised **US$1 per million base writes** and **US$0.10 per GB-month retained**, plus **US$2 per million filtered Postgres shape-log writes** for live Postgres Sync. The pricing FAQ states initial sync and snapshots are billed at the base write rate. Listed delivery egress is included. | Measure emitted shape updates across distinct scopes, initial snapshots, retention and proxy costs. [Pricing and billing units](https://electric.ax/pricing) |
| **Zero** | Core client and server are Apache-2.0. Public Cloud Zero docs advertise a managed service. A comparable current public price schedule could not be verified. | Get a quote or model the cache, replica and CVR/change storage, including staging and replicas. [Open source](https://zero.rocicorp.dev/docs/open-source) · [Cloud Zero](https://zero.rocicorp.dev/docs/cloud-zero) |
| **RxDB, Dexie, or a small custom HTTP path** | RxDB core is Apache-2.0, and its OPFS plugin is Premium. Dexie Cloud lists hosted seat and storage tiers and a separately priced self-host server. Ordinary HTTP uses the current cloud's CDN, request and egress pricing. | Include client storage licensing or database and CDN costs, plus the team's maintenance of replay, expiry, and purge. [RxDB package](https://github.com/pubkey/rxdb/blob/master/package.json) · [RxDB OPFS](https://rxdb.info/rx-storage-opfs.html) · [Dexie pricing](https://dexie.org/pricing) |

A cost model needs cold opens, warm opens, visible bytes per scope, changed
bytes delivered after fan-out, resync rate, peak connections, retained WAL
and cache retention. For illustration, **10,000 full opens × 20.79 MiB**
would transfer about **203 GiB** of serialized report bodies. With
2,000 cold opens at a hypothetical 2 MiB each and 8,000 warm opens at
0.1 MiB each, the corresponding transfer is about **4.7 GiB**. These are
scenario inputs and exclude engine assets, background sync, compression and
existing 304 savings. Measure these variables before treating any invoice or
savings as likely.
[Measured report size and workload](2026-12-08-federated-catalog-capacity-on-postgresql.md)

## Research method and decisions still open

The review read the repository implementation and previous measurements,
then retrieved primary vendor documentation, repositories, license texts,
pricing and platform references on 2026-12-08. Vendor performance statements
were used to identify risks and test conditions. The comparison contains no
measured vendor throughput or production pricing estimate. Exact URLs, HTTP
outcomes and SHA-256 digests are indexed in
[vendor source receipts](../../experiments/federation-load/evidence/2026-12-08/vendor-sources.json).
The workspace evidence bundle retains the fetched material. Confirm pricing,
feature availability and licensing against the candidate release before adoption.

The first prototype should answer whether a shared projection can keep the
same visible rows, cells, groups and actions while reducing the first-view
transfer and origin work. The handoff defines independent experiments for
delivery, sync, federation transfer, input recompute and authorization.
[Initiative handoff](2026-12-08-federation-performance-initiative-handoff.md)
