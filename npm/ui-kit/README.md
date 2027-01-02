# @seikika/ui

[Choose Vue components for a catalog view](https://seikika.com/authors/npm/).

Build entity and scorecard pages with the Seikika portal's shared Vue components. Use a build tool that handles TypeScript and Vue single-file components. In Astro, configure the Astro Vue integration before importing the components. Import the theme once and wrap the content in `.seikika-ui`, or use `PageFrame` to supply the wrapper.

```astro
---
import EntityPage from '@seikika/ui/components/EntityPage.vue';
import { entityOverview } from '@seikika/ui/entity';
import '@seikika/ui/theme.css';

const entity = entityOverview('service:checkout', 'Service', {
  title: 'Checkout',
  owner: 'group:payments',
  grafanaUrl: 'https://grafana.example.com/d/checkout',
});
---
<div class="seikika-ui">
  <EntityPage {entity}>
    <p>Operational details go here.</p>
  </EntityPage>
</div>
```

The example renders a Checkout page with its owner and Grafana link. Editors with Vue language support show prop descriptions at the point of use. See the component stories for examples of custom slots. [Storybook](https://seikika.com/storybook/)

The token documents live in `@seikika/design`. The CSS sheet ships as `@seikika/ui/tokens.css`. `theme.css` aliases `--bg`, `--accent`, `--pass`, and the other existing names onto those tokens. Page components keep using the aliases.

## API reference

### `@seikika/ui/entity`

Import `entityOverview` to prepare `EntityOverview` data from catalog fields. The helper uses the ID as the title when no title, display name, or name is available. It keeps the first link for each URL and filters links to HTTP and HTTPS URLs without credentials. The module exports `EntityOverview` and `EntityLink` as TypeScript types.

Import `entityHref` to map an entity ID to the hosted portal's `/e/` route. For example, `entityHref('service:checkout')` returns `/e/service%3Acheckout`. Supply your own resolver for a different route or base path.

`lifecycleTone(value)` returns the badge tone for a `lifecycle` value: `warning` for something on its way out, such as `deprecated`, `accent` for something unfinished, such as `experimental`, and `undefined` for the rest.

`reviewTitle(id, fields, titleOf)` names an assessment or a finding after what it judged, such as "Crate design of seikika-api". It returns `undefined` for any other entity.

`anyOf(approvers, nameOf)` says who can give an approval that a portal writes as `user:ann|group:platform`, such as "Ann or Platform".

### `@seikika/ui/components/EntityPage.vue`

Pass an `entity` from `entityOverview`. Optionally pass an `ownerHref` to link the owner, an `ownerLabel` to show a name instead of the ID, a `snapshot` ID to show its version, and a `heading` for the built-in header. The heading defaults to `h1`.

| Slot | Content |
|---|---|
| `breadcrumbs` | Navigation before the header. |
| `header` | Replacement for the built-in header. |
| `meta` | Replacement for the ID, kind, and snapshot line in the built-in header. |
| `header-actions` | Controls in the built-in header. |
| `facts` | Short facts beside the owner in the built-in header. |
| `default` | Main content after the owner and link list. |
| `scorecards` | Scorecards after the main content. |
| `actions` | Action controls after the scorecards. |

### `@seikika/ui/components/ScorecardPage.vue`

Pass a `title` and optional `description` to show a scorecard with the shared page header. Set `heading` to `h2` when the surrounding page supplies its own `h1`.

| Slot | Content |
|---|---|
| `breadcrumbs` | Navigation before the header. |
| `header` | Replacement for the built-in header. |
| `meta` | Metadata in the built-in header. |
| `header-actions` | Controls in the built-in header. |
| `default` | Scorecard details. |

### `@seikika/ui/components/PageFrame.vue`

Use `PageFrame` for a themed page with a main landmark. Supply `label` if the main landmark needs an accessible name.

| Slot | Content |
|---|---|
| `navigation` | Navigation before the main landmark. |
| `default` | Content inside the main landmark. |
| `footer` | Content after the main landmark. |

### `@seikika/ui/components/PageHeader.vue`

Pass a `title` and optional `description`. The `heading` defaults to `h1` and also accepts `h2`.

| Slot | Content |
|---|---|
| `title` | Replacement for the title text, inside the heading element. |
| `meta` | Context below the title and description. |
| `actions` | Controls beside the heading. |

### `@seikika/ui/components/SectionCard.vue`

Pass a `title` to group related content under a heading. The `heading` defaults to `h2` and also accepts `h3` or `h4`.

| Slot | Content |
|---|---|
| `title` | Replacement for the title text, inside the heading element. |
| `default` | Content below the heading. |

### `@seikika/ui/components/RoleMark.vue`

Pass `role="standard"` for a scorecard that rates catalog work, or `role="meta"` for a scorecard that rates a standard. The chip says **Standard** or **Meta-standard**. A ladder marks a standard. The same ladder inside a frame marks a meta-standard. The sentence for each is in the accessible name.

The chip uses the card, tint, line, and muted text already in the token sheet. It does not add a color. Level medals stay on `LevelBadge`. Use `scorecardRole` from `@seikika/ui/standard-role` to choose the role from a scorecard's kind. A comparison is neither role.

### `@seikika/ui/standard-role`

`StandardRole` tells you what a scorecard rates. Use `"standard"` for the work in the catalog and `"meta"` for the portal’s own model. `scorecardRole` reads the role from the report. A comparison scorecard with `compare` set has no role.

For a catalog kind, `modelPart` reads `kinds[kind].model`. See [kind roles](../../docs/decisions/D01M8Y7GGW77FDT9PYVJ3GN129S.md) for the mapping. `kindRole` returns `meta` for model entries, reserved kinds such as `Action`, `User` and `Group` (`kinds[kind].reserved`) and kinds that declare `role: meta`, such as a package’s `Waiver`. See [cataloging standards](../../docs/decisions/D01M99MSSYG6AVHB0KMES4WRTK9.md).

A reserved kind can explicitly declare `role: standard`. For example, `Language` and `Unit` return `standard` because they’re [kinds that describe work](../../docs/decisions/D01M9EKW8TNHM234TH7H35BRR3J.md).

For older reports, use the names in `MODEL_KIND_NAMES` (scorecard, rule, kind, field, portal connector, rubric, track, campaign, assessment). `roleFromId` and `roleForEntity` resolve the role for `scorecard:` and `rule:` IDs. `ROLE` supplies the visible word and sentence. `ROLE_ICON` supplies the ladder and framed ladder.

### `@seikika/ui/components/AppShell.vue`

The desktop-first frame for the portal and the report: an ink brand bar, a navigation rail and the page. At 1100px and above, the rail sits beside the page and stays in view while it scrolls. Below that, the rail's content stacks above the page, so hosts usually move it into a `SideSheet`. `navLabel` is the rail's accessible name. Rail content uses the `.sk-rail-group`, `.sk-rail-heading` and `.sk-rail-item` classes from `components.css`; mark the current item with `aria-current="page"`.

| Slot | Content |
|---|---|
| `bar` | The brand bar's content, such as `BrandMark`, the product name and global actions. |
| `nav` | The navigation rail. |
| `default` | The page. |

### `@seikika/ui/components/Badge.vue`

A short label for a state or a category. The word carries the meaning and the tone only reinforces it. `tone` is `neutral` (the default), `accent`, `success`, `danger`, `warning`, `judged` or `brand`. Keep `brand` for product moments, never a status. `variant` is `soft` (the default), `outline`, or `count`, a compact pill for a number beside a navigation item. `swatch` puts a category's own colour, such as a language's, before the label as a rounded square, since a round dot means a level; only `#RGB` and `#RRGGBB` are drawn.

| Slot | Content |
|---|---|
| `default` | The label. |

### `@seikika/ui/components/BrandMark.vue`

The Seikika calibration mark: three bands and a vermilion checkpoint, drawn as inline SVG so the offline report shows it without a file path. `size` is in CSS pixels and defaults to 28. `tone` is `paper` for light surfaces (the default), `ink` for the brand bar, or `mono` for one-color reproduction. Pass `label` for an accessible name. Omit it when a visible wordmark sits beside the mark, and the mark is then hidden from assistive technology.

| Slot | Content |
|---|---|
| `default` | A replacement mark. Operators rebrand by filling this slot. |

### `@seikika/ui/components/Button.vue`

A button, or a link styled as one when `href` is set. `variant` is `primary` (ink on paper, the one main action in a region), `secondary` (outlined, the default), `ghost` for toolbars, or `quiet` for inline actions in text. `size` is `md` or `sm` for dense toolbars. Small targets stay at least 24px. `type` is the native button type and defaults to `button`. `disabled` keeps the control visible and not actionable.

| Slot | Content |
|---|---|
| `default` | The label, with an optional leading glyph. |

### `@seikika/ui/components/Callout.vue`

A block that interrupts reading on purpose. `tone` is `info` (the default), `success`, `warning`, `danger` or `judged`. `title` is an optional bold first line. `role` is `note` (the default), `status` for a live update, or `alert` only for an error that needs attention now. Keep one decision per callout. Errors a reader can fix inside a form are field errors, not callouts.

| Slot | Content |
|---|---|
| `default` | The body. |

### `@seikika/ui/components/EmptyState.vue`

Says why a list is empty and the one next step. Pass `title`, a short phrase naming what is missing. It is not an error: use `Callout` for a failure.

| Slot | Content |
|---|---|
| `default` | The reason and the next step, such as a sentence and a `Button`. |

### `@seikika/ui/components/ScopeTree.vue`

Choose one scope in a hierarchy, such as an organization's divisions, portals and repositories. Pass `nodes` (see `@seikika/ui/scope-tree`) and a `label`. `v-model` is the selected node's `value`, empty for none. `showLabel` defaults to true. A filter field appears when the tree has at least `filterAt` nodes (default 10). It keeps each match's ancestors. A tree of up to 24 nodes opens fully. A larger one opens its first two levels and the path to the selection, and branches that arrive later open by the same rule. Setting `v-model` from outside, such as from a link to a deep scope, opens the path to it. Arrow keys move, Right and Left open and close a branch, Enter selects, and typing jumps to a name. Built on the Ark UI tree view.

### `@seikika/ui/components/ScopeTreeNode.vue`

One node of the scope tree and its children, rendered by `ScopeTree`. Pass `node` and its `indexPath` from the root. Use `ScopeTree` rather than this component.

### `@seikika/ui/scope-tree`

`ScopeNode` is one node: a `value` unique in the whole tree, a visible `label`, an optional `count` (such as entities in scope), an optional `note` (such as an error reaching that source) and optional `children`. `filterScopes(nodes, query)` keeps nodes whose label contains the query, case-insensitive, with their ancestors, and keeps a matching node's children whole. An empty query returns every node. `ancestorsOf(nodes, value)` returns the ancestors' values, outermost first, or `undefined` when the value is absent. `countScopes(nodes)` counts every node.

### `@seikika/ui/components/SideSheet.vue`

A panel that slides in from the edge for secondary work, such as exploring, filtering or previewing, and keeps the page in place behind it. `v-model:open` shows and hides it. Pass `title` and an optional one-line `description`. `side` is `end` (the default) or `start`. `size` is `wide` for tables and grids (the default) or `narrow` for navigation. Escape, the close button and the backdrop close it. Focus is trapped while it is open and returns to the trigger on close. Built on the Ark UI dialog. A closed sheet stays mounted with the `hidden` attribute.

| Slot | Content |
|---|---|
| `default` | The sheet's body. It scrolls inside the sheet. |

### `@seikika/ui/components/StatTile.vue`

One number a reader should remember. Pass `label` (what the number is, in a few words) and `value`, already formatted. `detail` is one sentence on what was counted and against what. `tone` colors only the value: `neutral` (the default), `success`, `danger` or `warning`. `href` makes the whole tile a link to its detail. Put tiles in an element with the `.sk-stats` class to lay them out in a row.

| Slot | Content |
|---|---|
| `visual` | An optional ring, bar or medal beside the number. |

### `@seikika/ui/components/CollectionView.vue`

One list of things, such as tracks, campaigns or kinds, as cards or a grid. Pass `noun`, the plural shown in the count and the switch, `shown` (items after filtering) and `total` (before). `v-model:layout` is `cards` or `grid` (see `@seikika/ui/collection-view`). `v-model:query` is the search text; pass `searchLabel` to show the search box, whose placeholder and accessible name it is. The host filters its own items with the query, so cards and grid show the same ones. Pass the final matching count as `shown`, even when the grid applies filters itself. Set `keepEmptyGrid` to retain the grid and its filter controls when those filters exclude every row.

| Slot | Content |
|---|---|
| `filters` | Selects that narrow this list, such as a side or a standing, beside the search. |
| `notice` | A line between the toolbar and the items, such as the active filter with a control to edit it, shown in either layout. |
| `cards` | The items as cards, shown when `layout` is `cards`. |
| `grid` | The items as a `DataGrid`, shown when `layout` is `grid`. |
| `empty` | Explain a zero count and offer recovery. Hidden when `keepEmptyGrid` keeps the grid open. Use the slot’s `clearSearch` callback to clear only the query and return focus to search. Use `focusSearch` to move focus after clearing a filter without changing the query. |

### `@seikika/ui/components/ViewSwitch.vue`

The cards-or-grid switch that `CollectionView` shows, for a page that lays out its own list. `v-model` is the layout. Pass `label`, the accessible name of the group, such as "Show tracks as". It is a `.sk-segmented` row of buttons with icons, the current one marked `aria-pressed`.

### `@seikika/ui/place`

`keptInPlace(key, initial)` is a `ref` for something that belongs to the reader's place, such as the text in a search box or a grid's filters. The browser's history entry keeps it, so going back finds it as it was, and a new visit starts from `initial`. `key` names the value among those of one page. Values must survive `JSON.stringify`.

### `@seikika/ui/collection-view`

`CollectionLayout` is `cards` or `grid`. `COLLECTION_LAYOUTS` lists them with the words the switch shows. `isCollectionLayout(value)` says whether a value, such as a `view` query parameter, names one. `useCollectionLayout(key, fallback, requested)` keeps one list's layout in local storage under `key`; a `requested` layout wins, so a shared link opens as it was sent. Storage failures keep the choice in memory.

### `@seikika/ui/components/Tooltip.vue`

A short hint on hover or focus. Pass `text`. `placement` is `top` (the default), `bottom`, `left` or `right`. Set `disabled` while an expanded description is visible. Give touch readers a way to open the information by tapping the trigger. Built on the Ark UI tooltip.

| Slot | Content |
|---|---|
| `default` | The trigger. It must be focusable, such as a button or a link. |

### `@seikika/ui/components.css`

The component skin. `@seikika/ui/theme.css` imports it, so most hosts do not import it on their own. It styles the kit components above and Ark UI parts by their `data-scope` and `data-part` attributes, so the same sheet styles an Ark component in Vue, React or Svelte. Every value is a token. It also provides:

| Class | Use |
|---|---|
| `.sk-input`, `.sk-select` | A text field or a native select in the kit's style. |
| `.sk-segmented` | A row of mutually exclusive buttons, with `aria-pressed` on the current one. |
| `.sk-rail-group`, `.sk-rail-heading`, `.sk-rail-item` | Navigation rail groups, their headings and their links. |
| `.sk-stats` | A responsive row of `StatTile`s. |
| `.sk-meta-surface`, `.sk-meta-banner` | A card or panel about the standards themselves: a double line on the tint. The banner is the same frame for a one-line note. |
| `.sk-sr` | Visually hidden text that assistive technology still reads. |

### `@seikika/ui/components/LevelBadge.vue`

Pass a `level`, such as `bronze` or `gold`, to display it using the theme's level colors. `null` and `undefined` display `none`. Object values use `DataValue`, including redaction markers.

### `@seikika/ui/components/ShareBar.vue`

Parts of a whole as one bar with a legend, such as what a repository is written in. Pass `parts` (`SharePart[]` from `@seikika/ui/share-bar`) and a `label` for the bar's accessible name. `max` (default 6) caps the segments; the rest fold into one labelled `restLabel` (default `Others`), linked to `restHref` when given. `emphasis` names the part to keep in full colour, and out of the rest, while the others are muted, as on one language's page. `bare` drops the legend. The bar is an image with a text alternative that lists every segment's share, and each part's colour is backed by its label in the legend.

### `@seikika/ui/share-bar`

`SharePart` is one part: a `label`, a `share` from 0 to 100, an optional `color` and `href`. `ShareSegment` is a part as the bar draws it, with a safe colour and `rest` on the folded segment. `shareSegments(parts, max, restLabel, keep)` sorts the parts largest first, drops those with no share, rounds to two decimal places and folds the parts past `max`, never the one labelled `keep`. `segmentName(segment)` is a segment's name in the legend, such as `4 other languages` for the folded one, and `shareSummary(segments)` is the bar's text alternative. `formatShare(share)` writes `71.2%`, a hundredth below 0.1% such as `0.05%`, and `<0.01%` below that. `safeColor(color)` returns a `#RGB` or `#RRGGBB` colour or `undefined`, and `categoryColor(index)` the token colour for a part with none of its own.

### `@seikika/ui/components/FlowMap.vue`

Boxes and labelled arrows that show who asks whom, and for what. Pass `nodes` and `edges` (see `@seikika/ui/flow-map`) and a `label` for the drawing's accessible name. It runs left to right, and top to bottom in a container narrower than 36rem. It measures nothing, so it renders on the server. The drawing is hidden from assistive technology, which reads the nodes' details and the arrows as a list. Keep it to about four columns and two rows, because three nodes side by side are too narrow on a phone. For entities and relations from a catalog, use `RelationGraph`.

### `@seikika/ui/flow-map`

`FlowNode` is one place: an `id`, a `label`, an optional `detail`, its `col` along the flow and `row` across it (a half sits between two rows), and a `state` of `active` (the default), `quiet` or `off`. `FlowEdge` joins `from` and `to` with a `label`. An `idle` edge is a dashed line without a label. `flowLayout(nodes, edges, direction)` returns a `FlowLayout`: each node as a `FlowBox` and each edge as a `FlowLine`, in percent of the drawing, for `wide` or `tall`. It throws when an edge names a missing node or two nodes share an id. `flowSentences(nodes, edges)` writes the edges in use as text.

### `@seikika/ui/components/StepPlayer.vue`

Walks a reader through a sequence, such as the stages of a migration. Pass `steps`, each with a unique `title`, and a `label`. `v-model` is the current position, from 0. Every step is a button, Previous and Next walk in order, and the arrow keys, Home and End move between the step buttons. A container narrower than 36rem shows the numbers and keeps the titles for assistive technology.

| Slot | Content |
|---|---|
| `default` | The current step. It receives `step`, the whole object you passed, and `index`. |

### `@seikika/ui/components/LayerMap.vue`

A system as stacked layers of blocks. Pass `layers` (see `@seikika/ui/layer-map`), a `label`, and `lit`, the ids of the blocks that one feature uses. Lit blocks are filled, the others are dashed, and each layer counts how many are used. An empty `lit` shows every block alike.

| Slot | Content |
|---|---|
| `after` | Content under a layer's blocks. It receives `layer`. |

### `@seikika/ui/layer-map`

`Layer` has an `id`, a `label`, an optional `detail`, its `blocks`, and `dense` to draw many small blocks as chips. `LayerBlock` has an `id` unique in the whole map, a `label` and an optional `note`. `litCount(layer, lit)` is the layer's count in words. `unknownBlocks(layers, lit)` lists lit ids that no layer has.

### `@seikika/ui/components/DataValue.vue`

Pass a `value` from a catalog field. The component shows nullish values as a dash, arrays as lists, and objects as key-value pairs. A redaction marker displays its available visibility or reason text. Supply `entityHref` to link entity references. Omit it to display those references as text. Supply `entityName` to show a reference by its name, such as `Rust` for `language:rust`, with the id as the link's title. `limit` (default 12) shows that many array items and a button for the rest. Set `tables` to show a list of similar scalar records as a table. Pass `field` with an optional `type` or `unit` to format the outer value with readable numbers, units, enum chips, short list chips, dates, or web links.

### `@seikika/ui/components/ValueProvenance.vue`

Place the graph icon beside an entity field or metric value. Pass the field or metric name as `label` and its recorded provenance as `trace`. Readers can inspect nodes in a desktop dialog or a mobile sheet. Escape closes the dialog and returns focus to the icon.

The `ProvenanceTrace` type takes the `result`, the `sources` it uses, an optional `operation` that connects them, and an optional `definition`. Pass `comparisons` for other reports of the same value. Set `presentation` to `judgment` to place the evidence and definition beside each other with a labeled Trace button. Each `ProvenanceNode` has a `label` and can carry a `value`, a visible `summary`, and `detail`, reference `items`, or a link with `href` and `linkLabel` for inspection. Supply only the evidence the current reader is allowed to see.

### `@seikika/ui/components/CascadeSelect.vue`

Pass `label` and `nodes`. Each node has a `label`, a `value`, and optional `children`. A node with children opens the next column. Set `disabled` on a node to keep it visible and skip it. `modelValue` is the selected paths, each path a list of values from the root to a leaf. `multiple` keeps the list open for another path. `error` is the recovery text for an invalid field. `placeholder` shows before a path is chosen. An empty `nodes` list says "No options."

The component is the Zag.js cascade-select machine with Seikika markup. The columns use `--cascade-surface`, `--cascade-text`, `--cascade-muted`, `--cascade-border`, `--cascade-highlight`, `--cascade-selected`, and `--cascade-danger`, which alias the semantic colors. Use a native select for a short flat list. The catalog grid uses this for a property and then one of its values.

### `@seikika/ui/cascade-select`

`CascadeNode` is one option in the tree. `label` is the visible name. `value` is stable among its siblings. Set `disabled` to keep the option visible and skip it. `children` opens the next column. Omit `children` for a leaf.

### `@seikika/ui/components/CascadeSelectLevel.vue`

One column of the cascade select, plus the next column when a branch is highlighted. `CascadeSelect` renders this column. Pass `node`, `indexPath`, `value`, `api`, and `collection`. The root column uses the synthetic root and empty paths. A disabled node stays in the column and does not open its children. The column mounts the options near its scrollport, the same way the data grid mounts rows. Options outside that window stay in the list and are not mounted. The highlighted option stays mounted.

### `@seikika/ui/components/DataGrid.vue`

Pass `columns`, `rows`, a `rowKey` function, and a `caption`. Each column supplies an `id`, `header`, and `value`. Set `group` so contiguous columns share a header band. Set `compact` to leave out that band and the visible caption where the page already names the table. Set `groupKey` when the visible value is not a stable identity. Set `href` to link a leaf and `context` for a second line. `aggregate` is `count` or `sum-series`. A `sum-series` column reads a seven-number array and uses `seriesLabel` in the accessible name. Columns with `visible: false` start hidden. Columns with `groupable: false` cannot become a grouping level. `size` is the initial width in pixels.

`grouping` is the ordered list of column ids. `columnOrder` is empty to keep declaration order. `columnVisibility` overrides the `visible` flag. `place` names the grid among those of its page, so that going back finds it scrolled as it was. `pinned` lists column ids stuck to the start edge. `initialSort` is applied once; later header clicks replace it. `height` is the scrollport's maximum block size and defaults to `min(70vh, 32rem)`. Pass `none` when the list should grow with the page instead of scrolling inside the card. The grid mounts only the rows near that scrollport. The **Columns** button, at the right end of the toolbar, opens a panel over the table that shows, hides, reorders, pins, and groups columns; Escape or a click outside closes it. Dragging a header reorders with the pointer; each header's column menu moves it left or right from the keyboard. The component emits `update:grouping`, `update:columnOrder`, `update:columnVisibility`, and `update:pinned`. It does not edit row values.

`sortValue` compares a column when the displayed text would sort in the wrong order, such as a formatted date or a level name. Missing sort values sort last. `sortDescFirst` makes the first header click descending. `presentation` is `text`, `level`, or `status`. A level cell uses `LevelBadge`. A status cell uses the theme's tinted word and reads `status` for the key (`pass`, `fail`, `unsure`, `unknown`, or `recorded`). `time` supplies the `datetime` attribute while the cell still shows `value`. `leafNoun` is the plural word in the status line when grouping changes the row count. It defaults to `entities`.

A group row opens and closes from a large disclosure button with a turning chevron, whose accessible name is the group's label and its row count. In every column it does not group by, a group row summarises the rows under it (`summarize` in `@seikika/ui/grid-aggregate`): the average and sum of a number column, a coloured bar and counts for a column with few distinct values (levels, statuses, yes/no, short enums), or the number of distinct values and empties for free text. Hovering or focusing the summary shows every value and its count; screen readers read the same sentence. A column with its own `aggregate` keeps it.

Each header has a column menu: sort ascending or descending, clear the sort, filter on the column, group or ungroup by it, move it left or right among the visible columns, pin it, and hide it. `sorting`, `filters`, and `match` are v-model props: the current sort, the filter conditions, and whether rows must match `all` or `any` of them. The component emits `update:sorting`, `update:filters`, and `update:match`. Set `type` (`text`, `number`, `boolean`, or `level`) so the filter offers the right comparisons. Set `levels` to order a level column from lowest to highest, `filterValue` when the filter should read something other than `value`, and `filterable: false` to leave a column out of the filter. A `sum-series` column cannot be grouped or filtered.

### `@seikika/ui/components/GridColumnMenu.vue`

The per-column menu `DataGrid` renders in each header. Pass `header`, `sort` (`false`, `asc`, or `desc`), `canSort`, `canGroup`, `grouped`, `canFilter`, `filtered`, `pinned`, `first`, `last`, and `canHide`. It emits `command` with a `ColumnCommand`: `sort-asc`, `sort-desc`, `sort-clear`, `filter`, `group`, `ungroup`, `left`, `right`, `pin`, `unpin`, or `hide`. The trigger's accessible name is "Column options for" the header. It is an Ark UI menu, so it is keyboard-operable.

### `@seikika/ui/components/GridFilterBuilder.vue`

The condition builder behind the grid's **Filter** button. Pass `columns` and `rows`, and bind `filters` and `match` with v-model. Each condition is a column, a comparison that fits the column's `type`, and a value. When a column has few distinct values, the value is a select of them. Otherwise it is a text input. A condition without a value yet matches every row. The exposed `add(column?)` appends a condition, optionally on one column.

### `@seikika/ui/data-grid`

`DataGridColumn` is the column definition passed to `DataGrid`. `DataGridAggregate` is `count` or `sum-series`. `DataGridPresentation` is `text`, `level`, or `status`. `DataGridSort` is one entry in `initialSort`.

`DataGridType` is the column's value type for filtering. `DataGridFilter` is one condition: a `column`, an `op` (`DataGridFilterOp`), and an optional `value`. `DataGridMatch` is `all` or `any`. `filterOps(type)` lists the comparisons for a type with their labels. `filterNeedsValue(op)` says whether a comparison takes a value. `matchesFilter(column, row, filter)` tests one row, and `filterRows(rows, columns, filters, match)` applies a whole filter. `sortRows(rows, columns, sorting)` orders rows the way the grid does: numbers as numbers, text in natural order, and missing values last in both directions, so cards can follow the grid's sort. `filterChoices(rows, column, limit)` returns a column's distinct values (a level column's `levels`), or `undefined` for number and yes/no columns and when there are more than `limit`.

### `@seikika/ui/grid-aggregate`

`summarize(column, rows, maxCategories?)` returns a `GridSummary` of one column over a group's rows: `number` (sum, average, min, max, count, empty), `distribution` (buckets of a value and its count, ordered by the column's `levels` for a level column, yes before no for a boolean, otherwise most common first; each bucket's `tone` is its level or status key), `distinct` (the distinct count and the three most common values, when there are more than `maxCategories`, six by default), or `empty`. It returns `undefined` for a column with its own `aggregate`. `summaryText(summary)` gives the cell's headline and second line; `summaryDetail(summary, header)` the full sentence for the tooltip and screen readers.

### `@seikika/ui/grid-view`

`useGridView(storageKey, defaults)` keeps grouping, column order, visibility, pinned columns, the filter, its `match`, and the sort for one browser storage key. Saved filters and sorts that no longer parse are dropped. The first render uses `defaults`. A saved layout replaces it after mount. `reset` restores `defaults`. `readGridView` and `writeGridView` are the storage helpers. Storage failures leave the current view usable.

### `@seikika/ui/components/Distribution.vue`

One value among its peers, small enough to sit beside the number. Pass every peer's `values` (the value's own included) and the `value`. The chart draws stacked dots while there are 30 values or fewer, bars when there are fewer than 6 distinct values, and a smoothed curve otherwise; `shape` forces one. A long tail switches to a log scale. With `better` (`lower` or `higher`), the peers the value beats are tinted; without it, the ones below it are. `thresholds` draw as dashed lines in their level's colour. The chart is `aria-hidden`: put the meaning in words beside it, for example with `standingWords` from `@seikika/ui/distribution`. Styles are in `@seikika/ui/components.css`.

### `@seikika/ui/distribution`

The geometry behind `Distribution.vue`, as pure functions. `chooseShape(values, shape)` picks dots, bars or a curve, and `skewed(values)` says whether a log scale fits. `scaleFor(values, thresholds, width)` returns a `Scale`. `binsFor` counts values per `Bin`, `dotsFor` piles one `Dot` per value (or returns `null` when a pile cannot fit at a readable size), and `density` samples a Gaussian kernel density. `beats(value, peer, better)` says whether a value does better than a peer. `standingWords(values, value, plural, better)` says where the value stands: "same as all 21 crates", "best of 4", "best, tied with 1", "better than 60% of crates", or, when no direction is known, "lowest of 4", "highest, tied with 1" or "higher than 50% of crates". `DistributionThreshold`, `DistributionShape`, `Better` and `MAX_DOTS` are the types and the dot limit.

### `@seikika/ui/components/RelationTable.vue`

Pass a forest of `rows` and a descriptive `caption`. Each branch is a keyboard-operable disclosure inside a native table. Set `expandRoots` to show the first level on entry. Supply `countLabel` for a numeric column and `seriesLabel` for dated bins. Include the units and window in the series label. All rows share a vertical scale. Missing observations display a dash. The table progressively reveals long lists.

### `@seikika/ui/components/RelationGraph.vue`

Pass the focused entity’s `subject` label and visible `edges`. The reader can filter by relationship and follow incoming and outgoing links. A neighbor without a destination renders as text. The component takes its data from its host and makes no network calls.

### `@seikika/ui/relations`

`RelationRow` carries a stable occurrence key, label, optional link, context, children, count and time series. `RelationEdge` carries a neighbor ID and label, a direction, a relation name and an optional destination. The caller supplies permitted destinations.

### `@seikika/ui/hierarchy`

Call `relationHierarchy(nodes, edges)` with visible `HierarchyNode` records and directed `{parent, child}` pairs to produce rows for `RelationTable`. An additional parent or a cycle creates a reference to the existing entity. Missing endpoints are omitted. The count is the number of direct connections.

### `@seikika/ui/tokens.css`

Import the token sheet once, or import `@seikika/ui/theme.css`, which includes it. The sheet sets these colors on `:root`. Inside `.seikika-ui`, a dark color scheme remaps each name to its dark value. Override a name on `.seikika-ui` after the sheet.

| Tokens | Controls |
|---|---|
| `--color-bg`, `--color-fg`, `--color-muted` | Page background, main text, and secondary text. |
| `--color-line`, `--color-card`, `--color-tint` | Borders, card surfaces, and tinted surfaces. |
| `--color-accent`, `--color-accent-bg` | The shared accent and its tinted background. |
| `--color-success`, `--color-danger`, `--color-warning` | Outcome colors. The theme aliases `--pass`, `--fail`, and `--unknown` point at these. |
| `--cascade-surface`, `--cascade-text`, `--cascade-muted` | Cascade select surface, item text, and placeholder, label, and disabled text. |
| `--cascade-border`, `--cascade-highlight`, `--cascade-selected`, `--cascade-danger` | Cascade select border, highlighted option, selected option text, and invalid border. |

These `--cascade-*` names are set on `.seikika-ui` and alias the semantic colors, so a dark color scheme recomputes them.

`--brand-mark` is the logo image. The default is `url("/brand/mark.svg")`. A rebrand sets that variable. The class `.sk-mark` paints it.

### `@seikika/ui/theme.css`

Import the stylesheet once. Override custom properties on `.seikika-ui` after the default stylesheet. The defaults follow the reader's light or dark color preference.

| Tokens | Controls |
|---|---|
| `--bg`, `--fg`, `--muted`, `--faint` | Page background, main text, secondary text, and subdued details. |
| `--line`, `--line-strong`, `--card`, `--tint`, `--raised`, `--shadow` | Borders, field borders, card surfaces, tinted surfaces, raised surfaces such as sheets and menus, and elevation. |
| `--accent`, `--accent-bg` | Links and focus outlines, plus their tinted background. |
| `--brand` | The vermilion brand color, for the mark and product moments. Never a status. |
| `--pass`, `--fail`, `--unknown` | Outcome colors. `--ok`, `--bad`, and `--warn` default to the same colors, respectively. |
| `--none`, `--bronze`, `--silver`, `--gold`, `--skipped` | Scorecard level and skipped-state fills. |
| `--none-ink`, `--bronze-ink`, `--silver-ink`, `--gold-ink`, `--skipped-ink` | Text colors for those states. |
| `--judged`, `--judged-bg`, `--lock` | Judgment foreground and background, plus the lock color, which defaults to `--judged`. |
| `--meta`, `--meta-bg` | Meta-standard ink and surface, the muted ink and the tint by default: anything about the standards themselves rather than the work. Keep them neutral; the double line, not a hue, is the cue. |

## Develop the package

Run `pnpm check` and `pnpm storybook` from the repository root.
