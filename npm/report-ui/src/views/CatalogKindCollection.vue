<script setup lang="ts">
/**
 * One kind's entities as cards or as the data grid. Both show the kind's featured facts (its manifest
 * `display`) beside a level for each scorecard that rates it, furthest behind first. The grid keeps a
 * reader's columns, grouping, filter and sort per kind; cards follow the grid's visible fields and
 * filter, so one choice shapes both, and either view edits the filter. `?level=` keeps the entities at one
 * lowest level, the level a kind's bar counts, as a condition on the Lowest level column. In a federated report each entity also says which source it came
 * from: a Source column to group and filter by, and a source picker kept in the address (`?source=`).
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import CollectionView from "@seikika/ui/components/CollectionView.vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import GridFilterBuilder from "@seikika/ui/components/GridFilterBuilder.vue";
import { filterNeedsValue, filterRows, sortRows, type DataGridColumn } from "@seikika/ui/data-grid";
import { lifecycleTone, principalLabel } from "@seikika/ui/entity";
import { useGridView } from "@seikika/ui/grid-view";
import { readDecision } from "../lib/verification";
import { unrunIn } from "../lib/bars";
import { entitySourceKeys, sourceLabel } from "../lib/federation";
import { currentRoute, liveQuery, replaceRoute } from "../lib/nav";
import { enc } from "../lib/href";
import { catalogCell } from "../lib/catalog-cell";
import { entityNamer } from "../lib/entity-relations";
import { factText, factValue, fieldValue, kindDisplay, names, numericField, type ShownField } from "../lib/kind-display";
import { kindNoun, kindTitle } from "../lib/kinds";
import { fill, ownLevel } from "../lib/levels";
import { useListLayout } from "../lib/list-layout";
import { matches } from "../lib/list-filter";
import { EVIDENCE, evidenceOf, evidenceState, LOWEST, LOWEST_LEVELS, isLowestLevel, levelOf, queryWithLevel, withLevel } from "../lib/level-filter";
import { hrefTo } from "../lib/nav";
import { shortId, title } from "../lib/rings";
import { catalogEntityPath, type Route } from "../lib/routes";
import { fmt, plural } from "../lib/words";
import { countsFor } from "../lib/roles";
import { useWorkspace } from "../lib/workspace";
import type { CatalogReport } from "../types";
import CatalogKindCard from "./CatalogKindCard.vue";
import KindPicks from "./KindPicks.vue";
import type { CatalogCell, KindRow } from "./catalog-types";

const props = defineProps<{
  data: CatalogReport; kind: string; route: Route; q: string; catalogIds?: ReadonlySet<string>;
  /** Each entity's weakest level across the scorecards that rate it, as the kind's bar counts it. */
  worst?: Readonly<Record<string, string>>;
  worstState?: ReadonlyMap<string, string>;
}>();
const emit = defineEmits<{ search: [value: string] }>();

const D = computed(() => props.data);
const display = computed(() => kindDisplay(D.value, props.kind));
const all = computed(() => (D.value.catalog || {})[props.kind] || []);

// Federation: where each entity came from. A report with no sources has none of this.
const sourcesById = computed(() => new Map(D.value.sources ? all.value.map(id => [id, entitySourceKeys(D.value, id)]) : []));
const sources = computed(() => [...new Set([...sourcesById.value.values()].flat())]);
const repositoriesOnly = computed(() => sources.value.length > 0 && sources.value.every(key => D.value.sources?.[key]?.repository));
const attribution = (id: string) => (sourcesById.value.get(id) ?? []).map(key => sourceLabel(D.value, key)).join(" · ");
const source = ref("");
watch(() => [props.route.query?.source, sources.value] as const, ([picked]) => {
  source.value = picked && sources.value.includes(picked) ? picked : "";
}, { immediate: true });
function pickSource(event: Event) {
  source.value = (event.target as HTMLSelectElement).value;
  const params = liveQuery();
  if (source.value) params.set("source", source.value);
  else params.delete("source");
  replaceRoute("catalog/" + enc(props.kind) + (params.size ? "?" + params : ""));
}
const inScope = (n: string, id: string) => Boolean(D.value.scores[n]?.[id] && D.value.scores[n][id].level !== "skipped");
const cards = computed(() => Object.keys(D.value.scorecards || {})
  .filter(n => countsFor(D.value, props.kind, n) && all.value.some(id => inScope(n, id)))
  .sort((a, b) => title(D.value, a).localeCompare(title(D.value, b))));
const allUnrun = computed(() => Object.fromEntries(cards.value.map(n => {
  const scoped = all.value.filter(id => inScope(n, id));
  return [n, scoped.length > 1 && scoped.every(id => unrunIn(D.value.scorecards[n], D.value.scores[n][id]).length > 0)];
})));

function cellsOf(id: string): CatalogCell[] {
  return cards.value.map(n => catalogCell(D.value, n, id, allUnrun.value[n]));
}
// Furthest behind first, as on a scorecard page: rows at none, then rows below their top level.
function rankOf(cells: CatalogCell[]) {
  return cells.reduce((n, c) => {
    if (!c.level) return n;
    const levels = D.value.scorecards[c.name]?.levels || [];
    return n + (c.level === "none" ? 1000 : 0) + (levels.length && c.level !== levels[levels.length - 1] ? 1 : 0);
  }, 0);
}

const rows = computed<KindRow[]>(() => all.value
  .filter(id => (!props.catalogIds || props.catalogIds.has(id)) && (!source.value || sourcesById.value.get(id)?.includes(source.value)))
  .map(id => {
    const fields = { ...D.value.entities?.[id]?.fields, ...D.value.entityOverview?.[id] };
    const original = D.value.entitySources?.[id]?.original;
    // Markdown headings can include invisible instructions for a table of contents.
    // Normalize only the displayed Doc title. Keep the original fields for inspection.
    const rawTitle = typeof fields.title === "string" ? fields.title : "";
    const label = props.kind === "Doc" ? rawTitle.split("<!--", 1)[0].trim() : rawTitle;
    const named = label || (typeof fields.name === "string" && fields.name ? fields.name : shortId(original ?? id));
    const summary = fieldValue(fields, display.value.summary);
    const cells = cellsOf(id);
    // A kind from one source says nothing by naming it on every row.
    const from = sources.value.length > 1 ? { source: attribution(id), sourceKey: D.value.entitySources?.[id]?.source ?? sourcesById.value.get(id)?.[0] ?? "" } : {};
    const lowest = cells.length ? props.worst?.[id] : undefined;
    return { id, name: named, href: hrefTo(catalogEntityPath(D.value, id)), summary: typeof summary === "string" ? summary : "", fields, cells, lowest, rank: rankOf(cells), ...from };
  })
  .sort((a, b) => b.rank - a.rank));

const levelOrder = (n: string) => ["none", ...(D.value.scorecards[n]?.levels || [])];
// A reference filters, sorts and groups by the name it shows, not the id behind it.
const shownValue = (field: ShownField, row: KindRow) => {
  const value = factValue(field, fieldValue(row.fields, field.field));
  return names(field, value) ? entityNamer(props.data)(value) || principalLabel(value) : value;
};
const decisions = computed(() => !props.data.publicCatalog && rows.value.length > 0 &&
  rows.value.every(row => readDecision(row.fields)));
const workspace = useWorkspace();
const columns = computed<DataGridColumn<KindRow>[]>(() => [
  { id: "name", header: kindTitle(D.value, props.kind), group: "Entity", size: workspace() ? 300 : 220, groupable: false, value: row => row.name, href: row => row.href, context: row => workspace() && row.summary ? row.summary : decisions.value || row.name === shortId(row.id) ? undefined : row.id },
  ...(sources.value.length > 1 ? [{
    id: "source", header: repositoriesOnly.value ? "Repository" : "Source", group: "Entity", size: 220,
    value: (row: KindRow) => row.source ?? "",
    groupKey: (row: KindRow) => row.sourceKey ?? "",
    groupLabel: (key: unknown) => sourceLabel(D.value, String(key)) || D.value.portal,
  } satisfies DataGridColumn<KindRow>] : []),
  { id: "summary", header: display.value.summary === "description" ? "Description" : display.value.facts.find(f => f.field === display.value.summary)?.label ?? "Summary", group: "Entity", size: 320, visible: false, groupable: false, value: row => row.summary },
  // The level the kind's bar counts: hidden, since each scorecard has its own column, but a level
  // bar's links filter on it.
  ...(cards.value.length ? [{
    id: LOWEST, header: "Lowest level", group: "Scorecards", size: 140, presentation: "level", type: "level", levels: [...LOWEST_LEVELS],
    visible: false,
    value: (row: KindRow) => row.lowest ?? undefined,
    sortValue: (row: KindRow) => row.lowest ? (LOWEST_LEVELS as readonly string[]).indexOf(row.lowest) : undefined,
  } satisfies DataGridColumn<KindRow>, {
    id: EVIDENCE, header: "Lowest level evidence", group: "Scorecards", size: 180, visible: false,
    value: (row: KindRow) => row.lowest ? evidenceState(props.worstState?.get(row.id)) : undefined,
  } satisfies DataGridColumn<KindRow>] : []),
  ...cards.value.map((n, index): DataGridColumn<KindRow> => ({
    id: "sc:" + n, header: title(D.value, n), group: "Scorecards", size: 150, presentation: "level", type: "level", levels: levelOrder(n),
    visible: !decisions.value && index < 4,
    value: row => row.cells[index].level ?? undefined,
    context: row => {
      const cell = row.cells[index];
      if (!cell.level) return;
      if (cell.unassessed) return "Not assessed";
      if (cell.unrun.length) return "Provisional · " + plural(cell.unrun.length, "missing check result");
    },
    sortValue: row => row.cells[index].level ? levelOrder(n).indexOf(row.cells[index].level!) : undefined,
  })),
  ...display.value.fields.map((field): DataGridColumn<KindRow> => ({
    id: "f:" + field.field, header: field.label, group: field.featured ? "Key facts" : "Fields", size: numericField(field) ? 120 : workspace() ? 140 : 180,
    visible: field.featured,
    type: numericField(field) ? "number" : field.type === "boolean" ? "boolean" : "text",
    value: row => factText(field, fieldValue(row.fields, field.field), entityNamer(props.data)),
    ...(field.field === "lifecycle" && workspace() ? { presentation: "status" as const, status: (row: KindRow) => lifecycleTone(fieldValue(row.fields, field.field)) ?? "plain" } : {}),
    // A reference filters and sorts by the name it shows, not the id behind it.
    filterValue: row => shownValue(field, row),
    sortValue: row => {
      const value = shownValue(field, row);
      return typeof value === "boolean" ? Number(value) : value === "" ? undefined : value;
    },
    groupKey: row => String(shownValue(field, row) ?? ""),
    sortDescFirst: numericField(field),
  })),
]);

// A workspace compares its entities by the facts their kind features, which a table shows best. A phone has no room for one.
const roomy = typeof matchMedia === "function" && matchMedia("(min-width: 900px)").matches;
/** A phone has room for the search and one button before the first result, so the filters open under it. */
const narrow = workspace() && typeof matchMedia === "function" && matchMedia("(max-width: 600px)").matches;
const layout = useListLayout(() => props.route, () => "catalog:" + props.kind, workspace() && roomy ? "grid" : "cards");
const view = useGridView(() => "seikika.grid.v1:kind:" + props.kind, () => ({
  grouping: display.value.groupBy ? ["f:" + display.value.groupBy] : sources.value.length > 1 ? ["source"] : [],
  columnOrder: [],
  columnVisibility: {},
  pinned: ["name"],
  filters: [],
  match: "all",
  sorting: display.value.sortBy ? [{ id: "f:" + display.value.sortBy.field, desc: display.value.sortBy.desc }] : [],
}));
const { grouping, columnOrder, columnVisibility, pinned, filters, match, sorting } = view;

// `?level=` sets the condition on the lowest level; the filter, edited in either view, writes it back
// without navigating. The saved view loads when the list mounts, so the address applies after it.
// Later links read the address itself: the route this list was given still names the level the
// reader may since have removed, so following the same link again would otherwise do nothing.
// The address is the only home of the level: a saved view that kept one from an earlier link drops
// it when the address names none, so the plain list is never quietly narrowed to one level.
function applyLevel(level: string | undefined, evidence?: string) {
  if (isLowestLevel(level)) {
    if (levelOf(filters.value) !== level || evidenceOf(filters.value) !== evidence || match.value !== "all") {
      filters.value = withLevel(filters.value, level, evidence);
      match.value = "all";
    }
  } else if (levelOf(filters.value)) filters.value = withLevel(filters.value, "");
}
function followed() {
  const live = currentRoute().slice(1);
  const at = live.indexOf("?");
  if ((at < 0 ? live : live.slice(0, at)) !== "catalog/" + enc(props.kind)) return;
  const params = new URLSearchParams(at < 0 ? "" : live.slice(at + 1));
  applyLevel(params.get("level") ?? undefined, params.get("evidence") ?? undefined);
}
onMounted(() => {
  applyLevel(props.route.query?.level, props.route.query?.evidence);
  addEventListener("hashchange", followed);
  addEventListener("popstate", followed);
});
onBeforeUnmount(() => {
  removeEventListener("hashchange", followed);
  removeEventListener("popstate", followed);
});
watch(filters, value => {
  const live = currentRoute().slice(1);
  const at = live.indexOf("?");
  const query = Object.fromEntries(new URLSearchParams(at < 0 ? "" : live.slice(at + 1)));
  const level = levelOf(value);
  const evidence = level ? evidenceOf(value) : undefined;
  if ((query.level || undefined) === level && query.evidence === evidence) return;
  const search = queryWithLevel(Object.keys(query).length ? query : props.route.query, level, evidence);
  replaceRoute("catalog/" + enc(props.kind) + (search ? "?" + search : ""));
}, { deep: true });
const lowestFilter = computed(() => levelOf(filters.value));
const levelLabel = computed(() => {
  const level = lowestFilter.value;
  if (!level) return "";
  const text = level === "unscored" ? "not scored" : ownLevel(props.data, props.kind, level);
  const state = evidenceOf(filters.value);
  return state ? text + " · " + state : text;
});
const filterableColumns = computed(() => columns.value.filter(column => column.filterable !== false && column.aggregate !== "sum-series"));
const filtersOpen = ref(false);

/** Featured facts with few enough values to pick from a list. */
const PICKABLE = 30;
const picks = computed(() => !workspace() ? [] : display.value.facts.filter(field => !numericField(field)).flatMap(field => {
  const id = "f:" + field.field;
  const values = [...new Set(rows.value.map(row => shownValue(field, row)).filter((v): v is string => typeof v === "string" && v !== ""))]
    .sort((a, b) => a.localeCompare(b));
  return values.length > 1 && values.length <= PICKABLE ? [{ id, label: field.label, values }] : [];
}));
const picked = (id: string) => filters.value.find(f => f.column === id && f.op === "is")?.value ?? "";
function pick(id: string, event: Event) {
  const { value } = event.target as HTMLSelectElement;
  const rest = filters.value.filter(f => f.column !== id || f.op !== "is");
  filters.value = value ? [...rest, { column: id, op: "is", value }] : rest;
}

const query = ref(props.q);
watch(() => props.q, value => { query.value = value; });
watch(query, value => { if (value !== props.q) emit("search", value); });

const searched = computed(() => rows.value.filter(row => matches(query.value, row.name, row.id, row.summary, row.source ?? "",
  D.value.entitySources?.[row.id]?.original ?? "", ...(D.value.entityObservations?.[row.id] ?? []).map(item => item.original))));
// A shared link can ask for grouping before the second source has arrived.
let groupedByLink = false;
watch(() => props.route.query?.group === "repository" && sources.value.length > 1, (canGroup) => {
  if (!canGroup || groupedByLink) return;
  groupedByLink = true;
  grouping.value = ["source"];
  layout.value = "grid";
}, { immediate: true });
// Cards follow the grid's sort too, so a kind that sorts by a fact, such as languages by share, reads the same in both.
const matched = computed(() => filterRows(searched.value, columns.value, filters.value, match.value));
const filtered = computed(() => sortRows(matched.value, columns.value, sorting.value));
const activeFilters = computed(() => filters.value.filter(f => columns.value.some(c => c.id === f.column) && (!filterNeedsValue(f.op) || (f.value ?? "").trim() !== "")).length);

// Cards show the facts the grid shows: its visible field columns, in its order, at most six.
const cardFields = computed<ShownField[]>(() => {
  const byId = new Map(display.value.fields.map(f => ["f:" + f.field, f]));
  const order = columnOrder.value.length ? columnOrder.value : columns.value.map(c => c.id);
  const visible = (id: string) => id in columnVisibility.value ? columnVisibility.value[id] !== false : columns.value.find(c => c.id === id)?.visible !== false;
  return order.filter(id => byId.has(id) && visible(id)).slice(0, 6).map(id => byId.get(id)!);
});

// One column of cards on a phone is long: a reader there gets a first screenful and the filters.
const FIRST = workspace() && !roomy ? 12 : 48;
const limit = ref(FIRST);
watch(() => [props.kind, query.value, filters.value], () => { limit.value = FIRST; }, { deep: true });
const paged = computed(() => filtered.value.slice(0, limit.value));
</script>

<template>
  <CollectionView v-model:layout="layout" v-model:query="query" :noun="kindNoun(data, kind)" :shown="matched.length" :keep-empty-grid="searched.length > 0" :total="rows.length" :search-label="'Search ' + kindNoun(data, kind) + ' by name'">
    <template #filters>
      <KindPicks v-if="!narrow" :picks="picks" :picked="picked" @pick="pick" />
      <button v-if="layout === 'cards' || narrow" type="button" class="sk-button kind-filter-toggle" data-size="sm" :aria-expanded="filtersOpen" :aria-controls="narrow ? 'kind-picks' : 'kind-card-filter'" :data-active="activeFilters ? '' : undefined" @click="filtersOpen = !filtersOpen">
        {{ narrow ? "Filters" : "Filter" }}<template v-if="activeFilters"> · {{ activeFilters }}</template>
      </button>
      <label v-if="sources.length > 1" class="kind-source"><span class="sr">Source</span><select :value="source" :aria-label="repositoriesOnly ? 'Source repository' : 'Catalog source'" @change="pickSource">
        <option value="">{{ repositoriesOnly ? "All repositories" : "All sources" }}</option>
        <option v-for="key in sources" :key="key" :value="key">{{ sourceLabel(data, key) }}</option>
      </select></label>
    </template>
    <template #notice>
      <div v-if="narrow && filtersOpen" id="kind-picks" class="kind-picks"><KindPicks :picks="picks" :picked="picked" @pick="pick" /></div>
      <p v-if="lowestFilter" class="kind-level-chip"><span class="sub">Lowest level</span>
        <button type="button" class="kind-chip" :aria-label="'Stop filtering to lowest level ' + levelLabel" @click="filters = withLevel(filters, '')">
          <span :class="['dot', { unscored: lowestFilter === 'unscored' }]" :style="lowestFilter === 'unscored' ? undefined : { background: fill(lowestFilter) }" aria-hidden="true"></span>{{ levelLabel }} <span aria-hidden="true">×</span></button>
      </p>
    </template>
    <template #empty="{ clearSearch, focusSearch }">
      <div class="empty">{{ query ? "No entities match “" + query + "”" + (activeFilters ? " with these filters." : ".") : "No entities match the filter." }}</div>
      <button v-if="query" class="link" @click="clearSearch">Clear search</button>
      <button v-if="activeFilters" class="link" @click="filters = []; focusSearch()">Clear filters</button>
    </template>
    <template #cards>
      <GridFilterBuilder v-if="filtersOpen" id="kind-card-filter" v-model:filters="filters" v-model:match="match" :columns="filterableColumns" :rows="searched" />
      <p v-if="activeFilters" class="sub kind-filter-note">{{ plural(activeFilters, "filter") + " " + (activeFilters === 1 ? "applies" : "apply") + " in cards and the grid alike: " + fmt(filtered.length) + " of " + fmt(searched.length) + " shown. " }}<button class="link" @click="filters = []">Clear filters</button></p>
      <div class="cards kind-cards">
        <CatalogKindCard v-for="row in paged" :key="row.id" :data="data" :row="row" :facts="cardFields" />
      </div>
      <div v-if="filtered.length > paged.length" class="more"><button class="link" @click="limit = Infinity">{{ "Show all " + fmt(filtered.length) + " (" + fmt(filtered.length - paged.length) + " more)" }}</button></div>
      <p v-if="decisions" class="sub">Select a subject for the clause, evidence and replay instructions. Switch to Grid to compare fields.</p>
      <p v-else-if="display.fields.length > cardFields.length" class="sub">{{ "Cards show the grid's first visible fields. Switch to the grid to choose them from " + plural(display.fields.length, "field") + "." }}</p>
    </template>
    <template #grid>
      <DataGrid v-model:grouping="grouping" v-model:column-order="columnOrder" v-model:column-visibility="columnVisibility" v-model:pinned="pinned"
        v-model:filters="filters" v-model:match="match" v-model:sorting="sorting"
        :columns="columns" :rows="searched" :row-key="row => row.id" :caption="kindTitle(data, kind)" :compact="workspace()" :leaf-noun="kindNoun(data, kind)" :height="workspace() && searched.length <= 100 ? 'none' : 'min(75vh, 44rem)'" />
    </template>
  </CollectionView>
</template>
