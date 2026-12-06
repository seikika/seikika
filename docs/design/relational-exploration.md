# Exploring relationships in Seikika

*Status: implemented for the hosted portal and report, D01M8MA9HBTJ84JSPWA3T2P7WGP.*

The operator and user SDLCs meet in the report. A reader should be able to start at a shared scorecard, identify its publisher, narrow the catalog to that branch, find the owning team, and follow an ownership edge in either direction. This design concerns the box that displays a portal's projected evidence.

## Choosing a representation

| Reader's question | Evidence and interaction | Design choice |
| --- | --- | --- |
| Where am I, and who published this? | A federation is a hierarchy of named mounts. A catalog entity can also carry observations from other publishers. | Show the publisher path at the current detail, including additional sources for an alias. Keep scope and the source map available in the shared report shell on hosted, embedded and offline pages. Preserve unavailable sources and their errors. |
| How do our teams divide up work? | Port catalog tables let readers group by properties, reorder groupings and save table views. Jira's list view and Coda's tables add column choice, order, and frozen columns. Excel freezes panes and outlines columns into bands. Group membership is a lens over entities. | Offer an ordered list of grouping dimensions from the current data. Kind, source, owner, scalar fields and outgoing relationship sets all work. Remove a grouping or append another and drill down to the actual entities. Readers add, hide, reorder, resize, and pin columns, including header bands. Save the view per portal and viewer in this browser. |
| What does a subtotal mean after filtering? | AG Grid distinguishes filtering leaf rows before aggregation from filtering groups by their aggregates. Port's chart drill-down exposes the contributing entities. | Apply scope, kind, text and selected property-value filters before grouping. Count each entity once per level, including entities with multiple owners. Count over the full matching set before limiting displayed rows. Expand a group's subtotal to inspect its members. |
| How is this team connected? | Backstage gives ownership, team membership and parenthood distinct named directional relations. Their inverses answer different questions. | Show the actual relationship name and both incoming and outgoing neighbors of an entity. The operator can project any visible relationship as a hierarchy in either direction. Shared children and cycles become navigable references. A federation edge conveys publication scope. Ownership and membership come from catalog edges. |
| How has activity changed? | Port distinguishes property history from a current count broken down by property. A score distribution alone contains no chronology. | Use a compact seven-bin chart for **dated assessments**. Groups share a vertical scale and use the same seven UTC days ending at the latest observation in the selected source scope. Its values count matching assessment records by assessment date. The accessible label gives the exact counts. A service group with no dated assessment records shows a dash. These bins measure recorded activity. Score trends would require a series of dated score observations. |
| How do keyboard and screen-reader users explore? | WAI-ARIA's treegrid defines a composite keyboard contract. Native tables expose row and column headers. The disclosure pattern gives each expansion control a name, an expanded state and native keyboard activation. | Use real table, caption, header, button and anchor elements. Readers can tab to disclosures, press Enter or Space, then follow individual links. Column order also moves from the column menu and from the header grip with the arrow keys. One-hop graph neighborhoods have explicit direction headings and relation text. Deep paths flatten into rows, with bounded visual indentation. |

## Data and navigation contract

The design system exposes `RelationTable`, `RelationGraph`, `relationHierarchy`, and `DataGrid`. The first two take data and destinations, independent of the report schema. The hierarchy projection keeps distinct IDs even when names coincide. Its iterative traversal also handles disconnected cycles. Source maps and relationship projections stay on `RelationTable`. The entity browser uses `DataGrid`.

## Catalog grid

`DataGrid` is the fitting around TanStack Table 9 and TanStack Virtual (D01M8TKEN9QQQ2K44P9369Z47GJ). Property filters use the cascade select: a property, then one of its values (D01M8TTFW0T8VQJPAX7NJAGEJG2). The chosen pair becomes a chip. Kind, text, and scope stay separate controls. The table engine groups, sorts, orders, hides, pins, and sizes columns. Header bands are contiguous columns that share a group label, so moving a column from Identity into Properties splits or joins the band. Aggregation is count and the seven-day assessment series. The component renders a native table. A scrollport with a maximum block size mounts only the rows near the viewport. A list can pass `none` and grow with the page instead. The status line counts the rows on the page against the rows loaded. The scrollport itself can take keyboard focus so the virtual window can move. This surface does not edit catalog values. Source maps and relationship trees are not column groups, so they stay disclosure tables.

The same grid is used where a reader compares many rows and chooses what to see:

| Screen | What the grid adds | What stays as it is |
| --- | --- | --- |
| Assessment runs | Group by result, rubric, assessor, or publisher. Show or hide the review note and the date. A short list grows with the page; a long list scrolls inside the card. | The rubric index, which is short and carries each rubric's description. A run's criterion results, evidence, and suggestions. |
| Portal search results | Group hits by publisher or owner. Pin the entity while the title scrolls. | The live query, including the fifty-result cap and the note to refine the search. |
| Your teams' entities | Sort by weakest level. Each scorecard is its own column, with the level badge, and can be hidden. | The snapshot mismatch and the empty team state. |

Scorecard entity rows stay disclosures: they carry the next level's blockers and every rule outcome. Catalog kind matrices stay level pills and identical-level groups. Campaign gaps stay the reason text. A rule's failing entities stay ordered by how far off they are. Source maps, relationship trees, connector tables, and the short deployment history stay disclosure tables or compact lists.

The report adapter reads the same audience-specific snapshot as the rest of the UI. Extra observations keep their provenance. The source menu includes only sources present in that snapshot. A branch includes its descendants. Selecting the local source isolates the root. Selecting a scope changes list views; a direct link to a detail still opens its original subject and shows the publisher. The hosted search retains its live matching service and offers grouping over the visible published catalog. Operations continue to describe the live host.

A scope can travel in a hash query parameter. The browser remembers grouping order, source, kind, property filters and search text under the current site path, portal and viewer. The UI remains usable if browser storage is unavailable. A reader can reset the view and select the whole federation. Source maps follow explicit parent keys. A slash in a repository name does not create an extra level.

## Rehearsals

- In the Seikika report, open the benchmark-authoring scorecard. Follow its source breadcrumb, inspect its three proposal entities, and clear the scope to return to the whole report.
- In a portal with team data, group by owner and then kind. Open a group to see the entities behind the subtotal. In Relationships, select the portal's actual team-parent or membership relation and reverse the direction to inspect the other end.
- Start in a kind with dated assessment records. Group its rows by assessor or verdict. Compare the count against the individual assessments and use the text alternative for the daily bins.
- On Assessments, group runs by result and hide the assessor. On the portal overview, read the weakest level first and hide a scorecard column. Search and group the hits by owner.

## Sources

- [Port catalog tables and grouping](https://docs.port.io/interface-builder/port-interface/page/catalog-page/)
- [Port entity views and saved table configuration](https://docs.port.io/interface-builder/port-interface/dashboards/data-widgets/entity-views/)
- [Port chart aggregation, historical series and drill-down](https://docs.port.io/interface-builder/port-interface/dashboards/data-widgets/charts/)
- [TanStack Table](https://tanstack.com/table/latest) and [TanStack Virtual](https://tanstack.com/virtual/latest), MIT, with a Vue adapter. Grouping, column order, visibility, pinning, and header groups are part of that table. Property filtering stays outside the table so grouping counts the filtered set.
- [Zag cascade select](https://zagjs.com/components/cascade-select), MIT. The property filter uses that machine. Markup and tokens stay in Seikika.
- [AG Grid row grouping](https://www.ag-grid.com/javascript-data-grid/grouping/) is documented as an Enterprise feature. The Community edition remains MIT and does not include it. [AG Grid filtering and aggregation](https://www.ag-grid.com/javascript-data-grid/aggregation-filtering/)
- [Tabulator](https://tabulator.info/) is MIT and includes grouping, movable columns, column groups, and a virtual DOM. It owns the table markup.
- [PrimeVue DataTable](https://primevue.dev/datatable/) is MIT and includes row grouping, column reorder, column groups, and virtual scrolling inside the PrimeVue theme.
- [RevoGrid](https://rv-grid.com/pro/) publishes an MIT core. Its feature list places row grouping, server-side grouping, and column-group reorder in the paid modules.
- [Backstage directional catalog relations](https://backstage.io/docs/features/software-catalog/well-known-relations/)
- [W3C Treegrid Pattern](https://www.w3.org/WAI/ARIA/apg/patterns/treegrid/), [Disclosure Pattern](https://www.w3.org/WAI/ARIA/apg/patterns/disclosure/) and [accessible two-header tables](https://www.w3.org/WAI/tutorials/tables/two-headers/)
