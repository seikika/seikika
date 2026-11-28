# Catalog loading measurements and release decision

**Keep the existing API and start measuring it in CI.** Search already has a projected, authorized read. The full report still costs almost a megabyte on the larger fixture. Use the full snapshot for exports, prototype an authorized live navigation index plus entity detail, and evaluate staging transport before adding a query or sync platform. The current UI contract can use those reads without changing third-party widgets.

## What the API costs

Five warmed local requests per endpoint. Times are median milliseconds, including body receipt. All three catalog sizes use the same fixture viewer and the same selected entity.

| Catalog entities | Full report bytes | Full report ms, before → reader fix | Entity bytes | Entity ms, before → reader fix |
| ---: | ---: | ---: | ---: | ---: |
| 21 | 16,848 | 3.8 → 3.2 | 2,675 | 1.3 → 1.1 |
| 121 | 107,038 | 15.3 → 15.9 | 2,675 | 2.7 → 1 |
| 1,021 | 929,638 | 133.8 → 130.4 | 2,675 | 105.4 → 2 |

On the combined release candidate the 1,021-entity read took **2.4 ms** and the full report took **130.1 ms**. The report contained 424,432 bytes of entities, 228,032 of scores, 145,185 of actions and 98,694 of entity overviews. A targeted entity response lacks some federation, navigation and projected-region data needed for the current page. The full response also incurs authorization, assembly and client processing after network compression.

The graph-reader fix preserved the full graph response, apart from independent snapshot identifiers, for all 21 fixture entities, two viewers, and three graph queries each. All 42 entity-detail relation arrays also matched. The permanent regression check covers both declared and field/owner-derived incoming edges.

## What users wait for

The following browser samples use the 1,021-entity fixture with a simulated 40 ms latency and 10 Mbit/s link. Times are medians of five cold contexts. The optional module includes all three frameworks in this deliberately mixed example.

| Build | First entity facts (ms) | Working UTC control (ms) | First search row (ms) | Widget bytes on search | Search response bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original extension branch | 1676 | 1715 | 752 | 336,080 | 20,613 |
| Load only after outlet mounts | 1567 | 2010 | 748 | 0 | 16,413 |
| Also preload on entity navigation | 1698 | 1724 | 738 | 0 | 16,413 |
| Release candidate | 1243 | 1281 | 476 | 0 | 16,413 |

The final live entity downloaded 111,563 encoded widget bytes when it actually needed the components. Returning from the Payments group showed the working UTC control in 15 ms with zero additional report requests across all five revisits. The exported document was 1,666,730 bytes. Its first facts and widget appeared in 1513 and 1610 ms on the same shaped connection.

The source-only widget loader saved traffic on search but delayed a direct entity widget. Starting the reviewed module on explicit entity navigation recovered that difference. Search still loads the full report alongside its result list. The projected row savings and the deferred widget bytes are independent of that report.

### Transport experiment

Two identical fixture reverse proxies served the same authorized report. Enabling gzip only for the report changed its encoded body from 929,638 to 36,917 bytes. Neither proxy shared a response between viewers. In the controlled pre-asset-compression run, first visible entity facts changed from 1690 to 885 ms. The release Lighthouse proxy experiment below uses the final public static-asset policy in both arms. Confirm deployment negotiation, cache separation and private-response policy before applying any equivalent proxy configuration in staging.

## Lighthouse

Each release cell uses five fresh Chromium contexts. Performance shows the median and observed range. LCP and total blocking time are independent median milliseconds. All rows verified the real catalog content in the audited tab. A final hosted-title adjustment produced a byte-identical CLI document and passed both browser engines. The first diagnostic run, before the static asset and layout fixes, scored entity 58, search 83, offline 69 on the reference fixture (one run).

### 21 entities

| Profile | Performance | Accessibility | Best practices | SEO | LCP (ms) | Blocking (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| entity | 93 (90–93) | 100 | 100 | 100 | 3,109 | 101 |
| search | 99 (99–99) | 100 | 100 | 100 | 2,047 | 15 |
| hostedExport | 98 (89–98) | 100 | 100 | 100 | 1,955 | 90 |
| localExport | 100 (100–100) | 100 | 100 | 100 | 187 | 0 |
| offline | 72 (55–73) | 100 | 100 | 100 | 4,482 | 122 |

### 1,021 entities

| Profile | Performance | Accessibility | Best practices | SEO | LCP (ms) | Blocking (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| entity | 74 (72–76) | 100 | 100 | 100 | 7,204 | 156 |
| search | 77 (77–77) | 100 | 100 | 100 | 6,533 | 16 |
| hostedExport | 97 (96–97) | 100 | 100 | 100 | 2,087 | 90 |
| localExport | 100 (100–100) | 100 | 100 | 100 | 196 | 37 |
| offline | 56 (55–56) | 100 | 100 | 100 | 8,845 | 122 |

### 1,021 entities with identity report proxy

| Profile | Performance | Accessibility | Best practices | SEO | LCP (ms) | Blocking (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| entity | 75 (67–76) | 100 | 100 | 100 | 7,215 | 141 |
| search | 77 (76–77) | 100 | 100 | 100 | 6,538 | 25 |

### 1,021 entities with gzip report proxy

| Profile | Performance | Accessibility | Best practices | SEO | LCP (ms) | Blocking (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| entity | 93 (93–94) | 100 | 100 | 100 | 3,093 | 105 |
| search | 99 (99–99) | 100 | 100 | 100 | 2,182 | 16 |

The default gate covers live entity, live search, gzip-hosted export and local export. The additional `offline` row deliberately transfers the raw export over mobile data. A run that includes any below-budget profile exits nonzero. Keep the 90 performance target visible for large catalogs. Success on a local or compressed copy does not cover a raw mobile download.

## Optimized distribution build

The same 1,021-entity fixture and all three example frameworks were built with Cargo’s shipping `dist` profile (release optimization and thin LTO). Five warmed calls returned the 2,675-byte entity view in **0.8 ms** and the 929,638-byte report in **22.2 ms**. The optimized projected search took 0.9 ms. On the 40 ms / 10 Mbit/s browser profile, first entity facts, the UTC control and the first search row took 1322, 1356 and 352 ms respectively. The standard mobile Lighthouse medians on the direct live routes were **76 for entity** and **77 for search**. Each audited category and individual run is in the raw record.

The shipping-profile run narrows the server CPU estimate. The large report still crosses the same network boundary. Confirm the authorized report’s actual encoding in staging, preserve private/no-store and viewer separation, and prioritize smaller authorized reads where large catalogs or slow links miss the route budget.

## Reproduction and limits

The initial controlled before/after series used main `89eb0a2f`, starting from the previous reviewed UI at `aee1b47c`. The release measurements used the combined tree after connector PR #187, main `b7c955db`. The final review branch was rebased on main `83a633f9` after connector documentation PR #188. All benchmarked catalog, Rust and UI sources matched the measured tree at that rebase. The controlled before/after series used the debug profile; the preceding distribution cross-check used the shipping profile. Runtime versions were Chromium 156.0.8078.79, Node 24.22.3 and Lighthouse 13.6.0 on an AMD EPYC 9V74 managed runner. The synthetic repositories have repetitive fields and compress well. Five samples, one browser/device class, a warm service, local OpenFGA and loopback emulation cannot establish production percentiles or offline mobile CPU performance. The application benchmark verifies the exact number of generated repositories. Lighthouse adds client metrics and an independent content assertion.

Before changing the live read model, collect consented aggregate timings on representative staging data, including guest, constrained viewer and federated cases. Measure compressed and decoded bytes, server latency, client CPU, and first usable field. Verify source-aware actions and redaction before enabling split reads. Revisit PowerSync for persistent offline edits and GraphQL when multiple clients need independently composed graph reads.

[Research and benchmark commands](RESEARCH.md) · [Lighthouse commands and budgets](LIGHTHOUSE.md) · [Individual machine-readable samples](measurements.ndjson)
