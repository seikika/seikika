# Choosing a catalog data-loading model

## Investigation log, 2026-11-28

1. Traced the live and static entries in `npm/ui/src/components/PortalApp.vue`, `npm/report-ui/src/report.astro` and `npm/report-ui/src/ReportApp.vue`. Public entry paths probe the public-catalog view. For authenticated users, the app then fetches the report and constructs navigation, summaries, meta entities and federated views. Entity detail separately reads the live entity view and ownership explanation. Authenticated search asks for up to 50 full visible entities. The CLI embeds the snapshot and executable in the export. Hosted Astro inlines the snapshot but can serve scripts as separate assets.
2. Checked the actual server handlers. `partial=true` lets local results render while federation is pending. The report handler still enumerates all local entity IDs and requests their visibility. The list endpoint already supports an authorized field projection and a cursor. The dedicated entity view checks visibility for one entity and returns actions, scores and freshness. It lacks the report's complete federation, navigation and projected-region context. The guest catalog list rejects the signed-in fields parameter. D43 defers the earlier trusted-document GraphQL proposal. [Decision](../../../docs/decisions/D01M7V8P2VT0000000000000000.md) · [GraphQL design](../../../docs/design/graphql.md)
3. Compared the following vendor and project documentation before choosing a benchmark. The product capabilities come from those sources. The adoption costs and thresholds below are engineering judgments about this codebase.

| Option | What it offers | Fit and work required here |
| --- | --- | --- |
| PowerSync | A sync service streams selected source data to client-side SQLite. Sync Streams select data by subscription and user. The web SDK supports worker-backed storage. | Worth piloting for a persistent, intermittently connected, editable client. The initial sync still needs a bounded working set. Seikika would need a durable projection of derived state, stream authorization consistent with OpenFGA, viewer-switch and revocation handling, and a plan for federation, storage and worker assets. A downloaded immutable report already works offline. [Architecture](https://docs.powersync.com/architecture/client-architecture) · [Sync Streams](https://docs.powersync.com/sync/streams/overview) · [Web SDK](https://docs.powersync.com/client-sdks/reference/javascript-web) |
| GraphQL with trusted operations | Selection sets can express different graph reads behind one API. Pagination, resolver batching, demand control and authorization are explicit design responsibilities. | Useful if UI clients repeatedly need different multi-hop neighborhoods. A resolver backed by the full report would retain its assembly cost. A fair prototype must push selection down into derived-state reads, share the existing authorization layer, bind to one snapshot and batch related reads. Static exports still need a materialized snapshot or an explicit offline provider. [Performance](https://graphql.org/learn/performance/) · [Authorization](https://graphql.org/learn/authorization/) · [Pagination](https://graphql.org/learn/pagination/) |
| TanStack Query for Vue | Per-key async server-state caching, invalidation and cancellation. Stale queries can refetch on mount, focus or reconnect. | Can coordinate repeated independent requests after the read model is split. A cache keyed to one report still transfers the full initial report. Seikika already aborts superseded requests and explicitly invites viewers to update their snapshot. Introducing shared caching needs viewer, audience, snapshot and source in cache identity, deliberate expiry, and coverage for permission changes. [Query defaults](https://tanstack.com/query/latest/docs/framework/vue/guides/important-defaults) · [Cancellation](https://tanstack.com/query/latest/docs/framework/vue/guides/query-cancellation) |
| Projected and paged HTTP views | Backstage's catalog API supports field selection and cursor-based traversal. Salesforce recommends selecting only the fields needed for a known component, and provides a GraphQL adapter when several objects or queries must be combined. | Seikika already owns the needed backend visibility and shape functions. First use projections for known list displays, measure the signed-in full report and the existing narrow reads, and preserve the richer offline export. [Backstage catalog API](https://backstage.io/docs/features/software-catalog/software-catalog-api/) · [Salesforce data guidelines](https://developer.salesforce.com/docs/platform/lwc/guide/data-guidelines.html) |

Apollo's normalized cache is another useful distinction. It can share one identified object across query results. A Seikika entity can have multiple source observations and viewer-specific redactions. A cache would need explicit source and audience scoping, snapshot invalidation, and a policy for permission changes. Normalization does not itself provide that policy. Electric's Postgres Shapes provide a different sync option, with server-defined row filters and column projections. A replicated table still needs to represent the *authorized derived catalog*, including child publications. Both products are relevant if the product requirements change toward long-lived shared state. [Apollo cache](https://www.apollographql.com/docs/react/caching/overview) · [Electric Shapes](https://electric.ax/docs/sync/guides/shapes)

Transport is a separate lever. Cloudflare lists JSON among its eligible compression media types. Actual negotiation depends on deployment and response configuration. Local CLI responses were measured directly. The benchmark also tests identical loopback proxies with identity encoding and with gzip applied only to the report response. It leaves search, JavaScript and HTML delivery alone to isolate the effect. No deployment configuration or response cache was changed. [Cloudflare compression](https://developers.cloudflare.com/speed/optimization/content/compression/)

## Benchmark questions

Measure full report versus one entity and one search page at reference size and with additional synthetic repositories. Measure cold interactive routes in the real browser, including report bytes, optional widget code and time to visible data. Keep API latency, response body size and browser readiness separate. Compare the same binary configuration, fixture, viewer and browser for before/after. A smaller API response is evidence about the read shape only; the existing entity endpoint alone cannot replace all current entity-page behavior.

## What changed in the frontend

The host accepts either an existing declaration array or a function that loads the operator's reviewed registry. Entity navigation starts the module download alongside the report. Other routes request the module when a field or layout outlet first mounts. All outlets in one app share the result. A stale loader completion is ignored after replacement or unmount. Existing declarations, fallback displays and synchronous field mounts keep their contracts. A standalone HTML file still embeds the code for portability.

Live search asks the existing API for `title,displayName,ownership,owner`, plus the ID, kind and provenance already in the server envelope. It retains the 50-row limit. The small public catalog uses its supported guest query; a cold direct search retries the guest form only on the server's specific capability response. Other authorization and server errors remain visible. A richer public report continues to search its published snapshot locally. Tests check the single projected signed-in request, guest fallback, error handling, zero widget requests during live search and the hosted catalog listing, and one module download shared across entity navigation.

The extension author still receives immutable scalar props for the selected entity and field. Cross-framework widgets do not acquire an API client, viewer credentials or a query language. Layout slots remain host-owned. Keeping reads in the host lets all frameworks benefit from a later backend read-model change without breaking the published authoring contract.

## Next data-model decision

1. Separate live navigation metadata from entity details. On a representative staging deployment, break the full report down by section and record compressed bytes, server response time, first visible facts and first working widget. Keep a separate cohort for guest, authenticated and federated pages. Measure counts, sizes and timings without recording field values, identity strings or search text.
2. Prototype an authorized navigation index, one paged catalog/search view, and a detail projection that supplies the four existing regions from **one snapshot**. Reuse the server's shaping, redaction and batched visibility checks. Preserve per-source observations, aliases, provenance and the identity used to decide action access. Prove parity for two viewers and federated entities before switching a live route. A direct entity view alone omits some of this context, and small response size alone cannot establish cheap assembly.
3. Keep the full report for explicit snapshot/export consumers. The hosted site could later publish immutable, versioned index and detail assets for *already publishable* data. That requires atomic version linkage, deterministic URLs and testing deep links with missing assets. The single-file CLI profile must continue to work from one document.
4. Revisit GraphQL under Seikika's D43 trigger: an independent UI client, or an entity page above its round-trip budget at p95. The current deep link can make four API requests (public-entry probe, report, detail, explanation); the last two can overlap. A request count is different from four serial round trips. Compare a trusted operation and a composite HTTP view with identical permissions, fields, cache state, snapshot and byte counts. Choose a schema when independently evolving clients and graph composition justify its operational and compatibility cost. [D43 design](../../../docs/design/graphql.md) · [Trusted operations](https://graphql.org/learn/security/)
5. Revisit PowerSync or Electric when users need ongoing offline reads or writes across sessions and reconnection. Test first-sync size, delta traffic, storage, permission revocation, account switching and mutation conflicts on a representative authorized dataset. Revisit TanStack Query when multiple independent live views actually share reads and invalidation logic. A checkout report viewed offline and an offline-editable synchronized app have different requirements.

## Running the benchmark

Use a local OpenFGA executable, Chromium and the extension-enabled debug CLI. The example check builds the binary and verifies rendering and redaction. Run commands from the repository root:

```sh
export SEIKIKA_OPENFGA_BIN=/absolute/path/to/openfga
export PLAYWRIGHT_CHROMIUM_EXECUTABLE=/absolute/path/to/chromium
examples/catalog-ui-extensions/check.sh
node npm/report-ui/scripts/catalog-loading-bench.mjs > loopback.json
BENCH_SIZES=1000 BENCH_NETWORK=shaped node npm/report-ui/scripts/catalog-loading-bench.mjs > shaped.json
BENCH_SIZES=1000 BENCH_NETWORK=shaped BENCH_PROXY=identity node npm/report-ui/scripts/catalog-loading-bench.mjs > proxy-identity.json
BENCH_SIZES=1000 BENCH_NETWORK=shaped BENCH_PROXY=gzip-report node npm/report-ui/scripts/catalog-loading-bench.mjs > proxy-gzip.json
```

Set `SEIKIKA_BIN` for a preserved earlier binary, `BENCH_RUNS` for repetitions, and `BENCH_LABEL` for a run label. The harness serves loopback-only ephemeral fixture portals, adds deterministic repository records, uses the fixture viewer Dave, checks that projected search rows match the displayed fields of full search rows, and removes the temporary portals on exit. The browser gets a fresh context per cold sample, while the server, browser process and OS can stay warm. After each direct-entity sample it navigates to the Payments group and back to measure a warm revisit. API timings include response-body receipt, exclude JSON decoding and discard one initial request per endpoint.

The DOM observer records when the first catalog definition term or first search-result link appears. A separate frame check records when the UTC control is present. These are application milestones. Production observability should also capture paint and interaction metrics by device and network. The browser records encoded response-body bytes; the API harness reports decoded bytes and an independently calculated gzip size. The paired proxy experiment measures real encoded bytes in the browser. [Resource Timing](https://www.w3.org/TR/resource-timing/) · [LCP methodology](https://web.dev/articles/lcp)

## Subsequent findings from implementation

The incoming-relationship reader seeded declared edges from the target's inbound map and then re-scanned the entire map for each potential source. Any declared edge recovered by that scan was already represented on the target and excluded by the existing relation-name rule. The revised reader scans source fields and applied ownership once per source. It preserves ordering, declared edges, visibility checks, and the existing rule for overlapping relation names. On this fixture with bounded fields/edges per entity, that removes a quadratic scan without introducing a new persisted index. The benchmark separately measures this handler and the full report.

Mobile Lighthouse identified a second issue in the live host. Replacing the SSR header above the app moved the whole app, and inserting the signed-in toolbar, summary and tabs moved search results. The authorized initial heading now lives inside the mount, and the pending shell reserves space for the arriving controls. The production build emits negotiated gzip and long-lived immutable caching for fingerprinted public scripts and styles. It preloads only static entry imports. Private documents and API data retain their existing caching policy. The single-file export puts its inline client after its content. None of these require an extension author to implement a data cache or change a component.

[Measurements and release decision](RESULTS.md) · [Repeatable Lighthouse checks](LIGHTHOUSE.md)

The earlier Seikika scale experiment measures derivation and scoring. It does not measure the authorized API response or browser startup, so it answers a separate part of the latency question. To repeat the shipping-profile cross-check, leave the example UI assets configured, build the CLI, then use its exact path:

```sh
export SEIKIKA_UI_EXTENSIONS="$PWD/examples/catalog-ui-extensions/dist/catalog.js"
pnpm build
cargo build --locked --profile dist -p seikika-cli
SEIKIKA_BIN="$PWD/target/dist/seikika" BENCH_SIZES=1000 BENCH_NETWORK=shaped \
  node npm/report-ui/scripts/catalog-loading-bench.mjs > distribution-loading.json
SEIKIKA_BIN="$PWD/target/dist/seikika" BENCH_REPOS=1000 LIGHTHOUSE_ROUTES=entity,search \
  node examples/catalog-ui-extensions/performance/lighthouse.mjs > distribution-scores.json
```

[Seikika scale profile](../../../docs/research-log/2026-11-20-scale-profile.md) · [HTTP encoding negotiation](https://www.rfc-editor.org/rfc/rfc9110.html#name-accept-encoding)

### Acceptance criteria for a smaller live read

A direct entity visit should obtain its authorized facts, embedded action permissions, and source identity independently of the full export. Navigation needs kind/count and tab metadata. A search page needs its authorized result rows and enough navigation metadata to leave the page. Both reads must identify the displayed snapshot. If the server advances between requests, keep the last coherent view or offer the existing update action. Do not combine old visibility with newly loaded fields.

Compare the candidate with the current full-report path for a local entity, a child-only entity, an aliased entity with observations from multiple sources, a redacted field, a guest and a viewer who loses access. Check region contents, source links, action eligibility, search display and back navigation. Measure cold and repeat reads on the same shaped network, including server time, compressed bytes, first usable facts and widget readiness. Keep the single-file export as the parity oracle for its published audience. If a small composite HTTP view meets those requirements and the route budget, its rollout can remain internal to the host. Independent clients with divergent graph queries would change that decision.
