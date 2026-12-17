# Rehearse a report reader rollback

*Status:* Implemented in the maintainer SDLC. The report reader ships these queries with the static reader. The SQLite example runs in tests. There is no new service, database migration, public API or scoring algorithm.

## What belongs in a reader?

We checked all 179 Vue and 79 TypeScript files under `npm/report-ui/src` at `295161a9`. A search for calls to filter, flatMap, reduce or sort matched 100 components and 50 TypeScript files. Browser state references (window, navigator, document, location, history or localStorage followed by a dot) matched 14 and three respectively. Reproduce with `rg -l '\.(filter|flatMap|reduce|sort)\(' npm/report-ui/src -g '*.vue'` and the corresponding glob or pattern. These signals include display work. They do not classify every match as a defect.

The largest Vue counts were ScorecardBody (22), MetaHealthView and FederationExplorer (20 each). Inspect those when extending their queries. We addressed the three jobs added in this stack first. They share facts, have testable answers and previously mixed search, eligibility or evidence selection with interaction code.

| Question | Source of the answer | What the view decides |
| --- | --- | --- |
| Where is this implemented? | [Inventory](../../npm/report-ui/src/model/inventory.ts) groups visible work by publisher and location and reports overlapping counts before pagination. | Folder controls, labels, links and focus |
| Is the requirement itself well tested? | [Quality](../../npm/report-ui/src/model/quality.ts) reads evaluator results, unknowns, omissions and assessment relationships. A repeated citation proves overlap only. | Disclosure, anchors and how to explain the evidence |
| What differs between these publications? | [Comparison](../../npm/report-ui/src/model/comparison.ts) matches the published definitions and counts explicit observations. Only a requested detail includes evidence. | Comparison layout, labels, navigation and sharing |

The [boundary test](../../npm/report-ui/scripts/reader-model.test.mjs) checks imports and browser globals. Keep these models independent of each other's feature logic and of Vue, storage, transport, route parsing and the DOM. They use report types and the existing role helpers. UI adapters retain the previous internal import paths. A display-only change should leave the serialized answers unchanged. Add a counterexample when changing which records count.

### Where a server can take over

1. Authorize the edition and resolve aliases, publication IDs and policy definitions for that complete edition. A query filter cannot confer access. Dropping other children before resolving identity can change results.
2. A reader can query an in-memory catalog. The SQLite test instead selects the requested scorecards by publisher and supplies only those scores, source records and associated entity facts. Both paths use the same comparison code. Include the selected publishers’ ancestors and the scorecards’ unassessed lists. A parent can flag a stale publication even when the child reported fresh data. An unassessed judgment cannot establish a pass. The test queries a nested publisher and a peer in both directions.
3. Send the JSON answer to the client. Keep the edition and authorization scope with any cached page or evidence. A future API must define validation, ordering, pagination, access control and freshness before exposing these internal objects to untrusted clients. A TUI or native app can consume the answer without reimplementing the scoring rules.

On the December 15 CNCF snapshot, the OpenFGA and Kubernetes summary read 17 score entries out of 3,395 and serialized to 3,892 bytes with the publication paths for nine rows. The compact input was 7,683,439 bytes. Count reads on the aggregated scores object with a Proxy and measure the UTF-8 length of JSON.stringify on each value. The browser still downloads and normalizes the full snapshot and scans scorecard keys. This is a projection size, not a transfer or latency measurement. Inventory and quality still build in-memory indexes. The database test covers comparison only.

## Before deployment

Save the last successful Pages artifact while available. Record its source SHA, run, digest, published versions and the actual standalone report. Keep the bytes outside the repository. The report can contain sensitive records. Use a trusted copy in a controlled environment. An archived reader runs JavaScript. Never load an untrusted archive in a privileged job.

The December 17 rehearsal used the public report with SHA-256 `1a59a60b695e299f1bb5863ec79e42d81b58a2f219bccdd39a8166c09de7cbc3`. [Pages run 49885285314](https://github.com/seikika/seikika/actions/runs/49885285314) built revision `58a437db`. Artifact download returned 403, so the recovery sample contains six served paths and their directly linked local assets, the embedded JSON, npm tarballs verified against registry integrity and the meta-scoring source. It cannot restore every site path. Rebuild the whole site from the recorded source in staging. A regenerated report can differ from the saved edition.

From the unpacked recovery sample, run `sha256sum -c SHA256SUMS`. Then run from the candidate checkout with Node 24, installed workspace dependencies and Chromium available to Playwright.

```sh
pnpm --filter @seikika/astro-report build
node npm/report-ui/scripts/reader-model.test.mjs
node npm/report-ui/scripts/reader-compatibility.mjs /path/to/site/report/index.html
```

The [browser rehearsal](../../npm/report-ui/scripts/reader-compatibility.mjs) checks the previous published report and the candidate OpenFGA edition in both readers. The old reader opens both failures for the existing rule link. The new reader can focus the individual item. New pinned findings use a distinct selector. On the old reader it falls back to the overview. On the new reader a changed edition hides the evidence. Older unpinned links carry no proof of identity. A digest checks the data only, never publisher authenticity. A new comparison or quality tab cannot appear on an older reader.

## During rollback

1. Pause release approval. If the site changed, restore the complete known-good deployment or rebuild it in staging, then run the rehearsal and the site's normal checks. Do not deploy a partial archive. Verify the served report hash if restoring the exact report.
2. Undo dependent changes newest first. At this checkpoint the order is reader boundaries, comparison, standard views, page inventory, software guide, then the CNCF reference. Keep newer unrelated work. Recheck the portal baseline and generated files. A clean Git reversal cannot undo published packages or copied reports.
3. If a version already shipped, pin known-good clients and issue a corrected version through the normal release process. Retain the original report for shared evidence. Reopen this review if an old link shows the wrong result, a private record becomes visible, or the in-memory and database answers disagree.

## Sources

- The [page inventory](page-inventory.md) describes the reader tasks. The [federation comparison audit](../audits/federation-comparison-2026-12-16.md) records the snapshot population and the limits of adjacent-pair checks.
- The [standalone builder](../../npm/site/src/lib/report-edition.mjs) embeds the reader and report. The [share policy](../../npm/report-ui/src/lib/snapshot-identity.ts) defines edition identity and limits. The [routing tests](../../npm/report-ui/scripts/guide.test.mjs) cover missing and mismatched pins.
- The [Pages workflow](../../.github/workflows/pages.yml) builds and deploys the website. The [version workflow](../../.github/workflows/version-packages.yml) controls the release candidate separately.
- The [SQLite test](../../npm/report-ui/scripts/reader-model.test.mjs) uses the [Node SQLite API](https://nodejs.org/docs/latest-v24.x/api/sqlite.html) to query a temporary database.
