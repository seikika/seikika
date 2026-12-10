# @seikika/astro-report

## 0.7.0

### Minor Changes

- Add an optional logo and brand color to portals and generated reports. The logo travels with the report for offline use, and Seikika adapts the navigation marker and header rule for contrast.
- The core resolves every file to a Language and the Units that own it (D01M9CRSW2S96VQCG91H9CDSGZN). Two reserved kinds, `Language` and `Unit`, are fed by the new `seikika-languages` core connector when the manifest has a `languages:` section, which also holds per-language profiles: tools by role and run mode, standards, review checklists, skills and dialects. `seikika resolve PATH` answers for one file, even one that doesn't exist yet, and `seikika skills preflight` starts with that answer. Classification follows GitHub Linguist through the `seikika-linguist` crate.
  
  The `languages` package now adds tokei's counts to the reserved `Language` as `tokei.*` fields instead of declaring its own `Language` kind: read `entity.tokei.code` where you read `entity.code`, and add `languages: {}` to a portal that includes the package. Entity pages show a Language's share, profile and checks, and a Unit's subject and languages.

### Patch Changes

- Updated dependencies
  - @seikika/ui@0.4.2

## 0.6.1

### Patch Changes

- Publish the shared UI components and exports used by Astro Report's provenance and grouped grid views. The Astro integration now resolves to a UI version that supplies those imports in clean consumer installs.
- Updated dependencies
  - @seikika/ui@0.4.1

## 0.6.0

### Minor Changes

- Federated reports can recognise explicitly shared federal standards, show team publications
  alongside the authoritative score, and compare like-for-like scores against a federal fleet.
  The report identifies version or definition drift before showing a comparison.

## 0.5.0

### Minor Changes

- A kind can declare `role: meta` when it holds records about the standards, so its scorecards count as meta-standards (D01M99MSSYG6AVHB0KMES4WRTK9). The meta-scoring package marks `Finding` and `Waiver` that way, and reports mark reserved kinds. The report keeps the two sides apart: a scorecard or rule page lists only cards of its own role and links to the other side, and the overview counts rated entities for the work alone, with a separate progress line under the meta-standards. Entity pages show one small chip per scorecard instead of a single lowest-level badge, and scorecard and rule pages describe themselves with their description, rationale and rules. In the rail, Meta-standards folds and starts closed, the Catalog item opens and closes its kinds, which start open, and a kind filter appears only for long lists. The meta-catalog lists unused reserved kinds at zero. Level bars and counts on the overview and catalog pages link to the list filtered to that level (`?level=`), the filter can be edited from the cards view, and its inputs sit in one row on wide screens.

### Patch Changes

- Updated dependencies
- Updated dependencies
  - @seikika/ui@0.4.0

## 0.4.0

### Minor Changes

- Assessment runs, portal search results, and a team's owned entities use the catalog data grid. Readers group rows, choose columns, and keep that layout in this browser. Levels and recorded results keep their badges. Dates and levels sort in their own order.
- Kinds can declare a `display` block: the summary field, up to eight featured facts with labels and units, and a default grouping. `seikika validate` checks it (`xref.display`), and reports publish each kind's field types with it. A kind's catalog page has cards and a grid; the grid has a menu on each column (sort, filter, group, move, pin, hide), a filter builder whose conditions fit each column's type, and it keeps its filter and sort per list. Entity pages lead with the featured facts. The rail lists each catalog's kinds. Scorecards group by track or kind, which link to their pages. The assessment page shows what was judged, linked to its catalog page, apart from the rubric and the meta-standards that rate the record.
- Reports say which kinds hold the portal's own model (`kinds[kind].model`) and whether each scorecard is a standard or a meta-standard (`scorecards[name].role`). The core works this out from the records that feed each kind, in the same way as `seikika describe portal`. `@seikika/ui` reads these marks through `modelPart`, `kindRole` and `scorecardRole`, and uses kind names only for older reports. A scorecard on a campaign or a track is now a meta-standard everywhere. The rail names each part of the model once: kinds whose tracks, campaigns, scorecards, rubrics or assessments have their own rail item are no longer listed again under Catalog. A federated report's kind pages use the same cards and grid as any other kind, with a Source column and a source picker.

### Patch Changes

- The catalog entity browser is a virtualized data grid. Readers group rows, and add, hide, reorder, resize, and pin columns, including header bands. Source maps and relationship trees stay disclosure tables.
- Updated dependencies
- Updated dependencies
- Updated dependencies
- Updated dependencies
  - @seikika/ui@0.3.0

## 0.3.0

### Minor Changes

- Assign scorecards and rubric assessments to lifecycle stages and inspect the results in the CLI or exported portal. Reuse current criterion judgments across stages.

## 0.2.0

### Minor Changes

- Explore federation sources, team ownership and catalog relationships with reusable disclosure tables and directed graph neighborhoods. Group visible entities by properties and relationships and retain a reader's view across navigation.
- Show configured Cloudflare Cron Triggers alongside Worker deployments in a service environment. Operators can enable the new read with `includeSchedules`.

### Patch Changes

- Preserve federation scope and alias observations, distinguish identically named filters, and find scoped results across live search pages. Report conflicting component publication keys and validate organization inventory in compact reports.
- Updated dependencies
  - @seikika/ui@0.2.0
