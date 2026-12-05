# @seikika/ui

## 0.3.0

### Minor Changes

- The catalog entity browser is a virtualized data grid. Readers group rows, and add, hide, reorder, resize, and pin columns, including header bands. Source maps and relationship trees stay disclosure tables.
- Assessment runs, portal search results, and a team's owned entities use the catalog data grid. Readers group rows, choose columns, and keep that layout in this browser. Levels and recorded results keep their badges. Dates and levels sort in their own order.
- Kinds can declare a `display` block: the summary field, up to eight featured facts with labels and units, and a default grouping. `seikika validate` checks it (`xref.display`), and reports publish each kind's field types with it. A kind's catalog page has cards and a grid; the grid has a menu on each column (sort, filter, group, move, pin, hide), a filter builder whose conditions fit each column's type, and it keeps its filter and sort per list. Entity pages lead with the featured facts. The rail lists each catalog's kinds. Scorecards group by track or kind, which link to their pages. The assessment page shows what was judged, linked to its catalog page, apart from the rubric and the meta-standards that rate the record.
- Reports say which kinds hold the portal's own model (`kinds[kind].model`) and whether each scorecard is a standard or a meta-standard (`scorecards[name].role`). The core works this out from the records that feed each kind, in the same way as `seikika describe portal`. `@seikika/ui` reads these marks through `modelPart`, `kindRole` and `scorecardRole`, and uses kind names only for older reports. A scorecard on a campaign or a track is now a meta-standard everywhere. The rail names each part of the model once: kinds whose tracks, campaigns, scorecards, rubrics or assessments have their own rail item are no longer listed again under Catalog. A federated report's kind pages use the same cards and grid as any other kind, with a Source column and a source picker.

## 0.2.0

### Minor Changes

- Explore federation sources, team ownership and catalog relationships with reusable disclosure tables and directed graph neighborhoods. Group visible entities by properties and relationships and retain a reader's view across navigation.
