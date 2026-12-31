# @seikika/ui

## 0.7.0

### Minor Changes

- `display.pages` in the portal's manifest places sections on the page of any kind, also one that a package defines. A component receives `fetch`, which asks the portal as the signed-in reader, and a block receives `hide`. `GET /v1/entities/{id}` says whether the caller may see what is kept for the entity's owners, and a surface learns the scope of a limited token. A surface may accept requests of up to 64 MiB with `maxRequestMiB`. A page of documentation shows its front matter, and a decision's status and date stand beside it in the list. An announcement stays the banner when more than 100 unread notifications came after it.

### Patch Changes

- Names where codes stood
  
  - Home calls its results "Results", and the link to the rule that fails most says which scorecard it belongs to.
  - Operations names what a failed read affects as the catalog does, and links each connector. It no longer says that there are no problems before every source was counted.
  - A request that waits for an approval says who asked and what it is about, in Notifications too.
  - Catalog cards write the level of each member beside it. It was only a color.
  - `useGridView` returns `changed`, and "Reset columns" shows only then.
  - "Skip to search" is the second stop of the Tab key.
  - A form for several templates starts with the one that has its name, and calls them by name.
  - The skip links can be seen. The header covered them.
  - In a portal without standards, the first link that is followed from Home moves the focus to the new page's heading. It was lost, so a keyboard or screen reader started over at the top.
  - "Create and request" lists the actions with what each one does. An action has a page of its own with three steps: fill in, review, follow. The review shows every answer, and "Change answers" goes back to the form.
  - Search suggestions start with components, say what each one does, and hold at most three of one kind while other kinds match. The number of suggestions is spoken. Results can be narrowed to one kind.
  - Search no longer names an owner for a team or a person that has none.
  - Enter on a section of the menu that is already open goes into the page.
  - Back in Search keeps the kind that the results were narrowed to, and in Notifications the item that was opened. A page that links twice to the same address gets the focus on the link that was used.
  - A review that nobody has done yet says "Not assessed" in the list of checks. It said "Failed" there and "awaiting review" below.
  - The results name the scorecards that have no results yet and say what is left out of the count. An entity's page keeps them apart from scorecards that do not cover it, which are now "Not in scope" everywhere.
  - Refreshing an entity says what happened in place of a snapshot number, and "Review assigned standards" shows only where there is something to decide.
  - `@seikika/ui/entity` exports `kindWords`, which says a kind's name the way every page does.
  - Home, the check map and the standards pages no longer count a review that nobody has done as a failure. It is "Not assessed" on every page.
  - Everything in the catalog is an "entity" on Home and in the check map, which also said "item".

## 0.6.0

### Minor Changes

- Three components draw explanations: `FlowMap` for boxes and arrows, `StepPlayer` for a sequence that readers step through and `LayerMap` for a stack of parts.
- The home page says when what your teams own was last read from its sources (`read_at` in `GET /v1/views/home`). The table of a catalog kind starts higher in the hosted portal, a finished request opens what it made, and `DataGrid` has a `compact` prop. The Backstage package labels direct dependents "Used directly by".
- The hosted portal opens on what your teams own. Search suggests entities, documentation and API operations while you type, and an account menu holds your name, the theme and sign-out. An `owner` field that holds a group or user id names the entity's owner. A page lists the names it uses that are not in the catalog.
- The home page of a portal starts with what needs the reader: approvals, requests that failed, urgent messages, failing rules, and entities of their teams that refer to something missing or deprecated. It also says what was checked and found in good order, and which requests still wait for somebody else. Lifecycles such as `experimental` and `deprecated` stand out in lists and on entity pages. `@seikika/ui/entity` exports `lifecycleTone` for the same purpose.
- The hosted portal works better on a phone: filters open from one button so the list starts on the first screen, and the tables in Operations and Kubernetes become labelled rows. The home page reads up to 1,000 messages and says when older ones were not read. Opening another page loads the newest catalog by itself. When the server is down, the page says when its data was loaded. Documentation pages show their owner and lifecycle, and code blocks have a copy button. A field that lists links shows them as links. The keyboard focus stays in place after a retry, a dismissed announcement and changes in the inbox. Portal setup is listed only for administrators.

## 0.5.3

### Patch Changes

- Explore software from its inventory, follow a record to its checks and available actions,
  and review the standards themselves. Shared findings can verify a static report’s data ID.
  
  Correct the explanation of why a rule needs explicit tests for passing and failing examples.

## 0.5.2

### Patch Changes

- Follow the guide links from package listings, actions, plugins and the server image to find setup instructions. Each guide links back to the corresponding distribution or source.

## 0.5.1

### Patch Changes

- Explore relationships and campaign gaps, save report views locally, compare
  snapshots and print a brief. Keep work checks separate from meta-standards.
  
  Try the public OpenClauseSpec 0.3.0-draft.1 with the independently versioned
  seikika-core library and seikika-verify CLI. See https://seikika.com/start/openclausespec/.
  
  Pass an explicit installer to tools config with --for. In seikika-exec,
  held_before and the first argument of observation now use Option<bool>.
  A historical run with no baseline cannot establish that the action caused
  an observed effect.

## 0.5.0

### Minor Changes

- Reports show what the code is written in. `Language` and `Unit` are listed with the work's kinds rather than in the meta-catalog, because the core now declares them `role: standard` (D01M9EKW8TNHM234TH7H35BRR3J); a scorecard on either is a standard. The overview opens with the share of each language, in Linguist's colours, and names the languages whose files no profile covers. A crate's or package's page says which languages its unit is written in, a language's page shows its place in the whole and links its standards, and the Language list sorts by share.
  
  A kind's `display` takes `sortBy`, the field cards and the grid first sort by (`-share` puts the largest first), and cards now follow the grid's sort. `@seikika/ui` adds `ShareBar` for parts of a whole, a `swatch` on `Badge`, and `sortRows`. Pages of a kind no scorecard rates leave out the scorecard count and level rings.
  
  A field that refers to an entity, such as a unit's primary language, shows the entity's name on cards, in the grid and on its page; `DataValue` takes `entityName` for this. When two kinds link an entity through relations of the same name, its page lists each kind's links separately, titled with the kind. A display label for the inbound side (`^name`) may name a `ref` field as well as a relation.
  
  The `seikika-languages` connector adds `coverage` to each language (`yes`, `missing`, or `not needed` when every file is left out) and `leftOutFiles`, the count of files left out: those an `exclude` entry matches, and generated or `.gitattributes`-vendored files that no dialect names, writes `share` as null for a language none of whose bytes count, such as data and prose, and gives a share below 0.1% to a hundredth instead of rounding it to 0. A language's page names Linguist's generated and vendored counts on their own line, apart from the files left out. Under the language card, the overview says the status and the repository level in one line and links the status card below the inventory.

## 0.4.2

### Patch Changes

- Add an optional logo and brand color to portals and generated reports. The logo travels with the report for offline use, and Seikika adapts the navigation marker and header rule for contrast.

## 0.4.1

### Patch Changes

- Publish the shared UI components and exports used by Astro Report's provenance and grouped grid views. The Astro integration now resolves to a UI version that supplies those imports in clean consumer installs.

## 0.4.0

### Minor Changes

- Data grid group rows open from a larger disclosure button with a turning chevron and a row-count pill, and summarise each column they do not group by: average and sum for numbers, a coloured distribution with counts for few values, and distinct and empty counts for free text, with every value and count on hover or focus (`@seikika/ui/grid-aggregate`). The **Columns** settings open as a panel over the table from the right end of the toolbar, and close on Escape or a click outside. The filter builder lays its rows out in one line on wide containers. `kindRole` counts reserved kinds and kinds that declare `role: meta` as meta, and `CollectionView` gains a `notice` slot for a line, such as the active filter, shown in either layout. Tooltips mount only while open.
- A kind can declare `role: meta` when it holds records about the standards, so its scorecards count as meta-standards (D01M99MSSYG6AVHB0KMES4WRTK9). The meta-scoring package marks `Finding` and `Waiver` that way, and reports mark reserved kinds. The report keeps the two sides apart: a scorecard or rule page lists only cards of its own role and links to the other side, and the overview counts rated entities for the work alone, with a separate progress line under the meta-standards. Entity pages show one small chip per scorecard instead of a single lowest-level badge, and scorecard and rule pages describe themselves with their description, rationale and rules. In the rail, Meta-standards folds and starts closed, the Catalog item opens and closes its kinds, which start open, and a kind filter appears only for long lists. The meta-catalog lists unused reserved kinds at zero. Level bars and counts on the overview and catalog pages link to the list filtered to that level (`?level=`), the filter can be edited from the cards view, and its inputs sit in one row on wide screens.

## 0.3.0

### Minor Changes

- The catalog entity browser is a virtualized data grid. Readers group rows, and add, hide, reorder, resize, and pin columns, including header bands. Source maps and relationship trees stay disclosure tables.
- Assessment runs, portal search results, and a team's owned entities use the catalog data grid. Readers group rows, choose columns, and keep that layout in this browser. Levels and recorded results keep their badges. Dates and levels sort in their own order.
- Kinds can declare a `display` block: the summary field, up to eight featured facts with labels and units, and a default grouping. `seikika validate` checks it (`xref.display`), and reports publish each kind's field types with it. A kind's catalog page has cards and a grid; the grid has a menu on each column (sort, filter, group, move, pin, hide), a filter builder whose conditions fit each column's type, and it keeps its filter and sort per list. Entity pages lead with the featured facts. The rail lists each catalog's kinds. Scorecards group by track or kind, which link to their pages. The assessment page shows what was judged, linked to its catalog page, apart from the rubric and the meta-standards that rate the record.
- Reports say which kinds hold the portal's own model (`kinds[kind].model`) and whether each scorecard is a standard or a meta-standard (`scorecards[name].role`). The core works this out from the records that feed each kind, in the same way as `seikika describe portal`. `@seikika/ui` reads these marks through `modelPart`, `kindRole` and `scorecardRole`, and uses kind names only for older reports. A scorecard on a campaign or a track is now a meta-standard everywhere. The rail names each part of the model once: kinds whose tracks, campaigns, scorecards, rubrics or assessments have their own rail item are no longer listed again under Catalog. A federated report's kind pages use the same cards and grid as any other kind, with a Source column and a source picker.

## 0.2.0

### Minor Changes

- Explore federation sources, team ownership and catalog relationships with reusable disclosure tables and directed graph neighborhoods. Group visible entities by properties and relationships and retain a reader's view across navigation.
