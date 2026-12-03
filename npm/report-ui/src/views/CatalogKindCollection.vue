<script setup lang="ts">
/**
 * One kind's entities as cards or as the data grid. Both show the kind's featured facts (its manifest
 * `display`) beside a level for each scorecard that rates it, furthest behind first. The grid keeps a
 * reader's columns, grouping, filter and sort per kind; cards follow the grid's visible fields and
 * filter, so one choice shapes both.
 */
import { computed, ref, watch } from "vue";
import CollectionView from "@seikika/ui/components/CollectionView.vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import { filterNeedsValue, filterRows, type DataGridColumn } from "@seikika/ui/data-grid";
import { useGridView } from "@seikika/ui/grid-view";
import { unrunIn } from "../lib/bars";
import { basisCounts } from "../lib/basis";
import { factText, factValue, fieldValue, kindDisplay, numericField, type ShownField } from "../lib/kind-display";
import { kindNoun, kindTitle } from "../lib/kinds";
import { useListLayout } from "../lib/list-layout";
import { matches } from "../lib/list-filter";
import { hrefTo } from "../lib/nav";
import { shortId, title } from "../lib/rings";
import { catalogEntityPath, type Route } from "../lib/routes";
import { unassessedIn } from "../lib/tracks";
import { fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";
import CatalogKindCard from "./CatalogKindCard.vue";
import type { CatalogCell, KindRow } from "./catalog-types";

const props = defineProps<{ data: CatalogReport; kind: string; route: Route; q: string; catalogIds?: ReadonlySet<string> }>();
const emit = defineEmits<{ search: [value: string] }>();

const D = computed(() => props.data);
const display = computed(() => kindDisplay(D.value, props.kind));
const all = computed(() => (D.value.catalog || {})[props.kind] || []);
const inScope = (n: string, id: string) => Boolean(D.value.scores[n]?.[id] && D.value.scores[n][id].level !== "skipped");
const cards = computed(() => Object.keys(D.value.scorecards || {})
  .filter(n => all.value.some(id => inScope(n, id)))
  .sort((a, b) => title(D.value, a).localeCompare(title(D.value, b))));
const allUnrun = computed(() => Object.fromEntries(cards.value.map(n => {
  const scoped = all.value.filter(id => inScope(n, id));
  return [n, scoped.length > 1 && scoped.every(id => unrunIn(D.value.scorecards[n], D.value.scores[n][id]).length > 0)];
})));

function cellsOf(id: string): CatalogCell[] {
  return cards.value.map(n => {
    const sc = D.value.scores[n]?.[id];
    const level = sc && sc.level !== "skipped" ? sc.level : null;
    return {
      name: n, level, quiet: allUnrun.value[n],
      unassessed: level ? unassessedIn(D.value, n, id) : false,
      unrun: level ? unrunIn(D.value.scorecards[n], sc) : [],
      sc: title(D.value, n),
      judged: Boolean(basisCounts(D.value.scorecards[n]?.rules).judged),
    };
  });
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
  .filter(id => !props.catalogIds || props.catalogIds.has(id))
  .map(id => {
    const fields = { ...D.value.entities?.[id]?.fields, ...D.value.entityOverview?.[id] };
    const named = typeof fields.title === "string" && fields.title ? fields.title : typeof fields.name === "string" && fields.name ? fields.name : shortId(id);
    const summary = fieldValue(fields, display.value.summary);
    const cells = cellsOf(id);
    return { id, name: named, href: hrefTo(catalogEntityPath(D.value, id)), summary: typeof summary === "string" ? summary : "", fields, cells, rank: rankOf(cells) };
  })
  .sort((a, b) => b.rank - a.rank));

const levelOrder = (n: string) => ["none", ...(D.value.scorecards[n]?.levels || [])];
const columns = computed<DataGridColumn<KindRow>[]>(() => [
  { id: "name", header: kindTitle(D.value, props.kind), group: "Entity", size: 220, groupable: false, value: row => row.name, href: row => row.href, context: row => row.name === shortId(row.id) ? undefined : row.id },
  { id: "summary", header: display.value.summary === "description" ? "Description" : display.value.facts.find(f => f.field === display.value.summary)?.label ?? "Summary", group: "Entity", size: 320, visible: false, groupable: false, value: row => row.summary },
  ...cards.value.map((n, index): DataGridColumn<KindRow> => ({
    id: "sc:" + n, header: title(D.value, n), group: "Scorecards", size: 150, presentation: "level", type: "level", levels: levelOrder(n),
    visible: index < 4,
    value: row => row.cells[index].level ?? undefined,
    sortValue: row => row.cells[index].level ? levelOrder(n).indexOf(row.cells[index].level!) : undefined,
  })),
  ...display.value.fields.map((field): DataGridColumn<KindRow> => ({
    id: "f:" + field.field, header: field.label, group: field.featured ? "Key facts" : "Fields", size: numericField(field) ? 120 : 180,
    visible: field.featured,
    type: numericField(field) ? "number" : field.type === "boolean" ? "boolean" : "text",
    value: row => factText(field, fieldValue(row.fields, field.field)),
    filterValue: row => factValue(field, fieldValue(row.fields, field.field)),
    sortValue: row => {
      const value = factValue(field, fieldValue(row.fields, field.field));
      return typeof value === "boolean" ? Number(value) : value === "" ? undefined : value;
    },
    groupKey: row => String(factValue(field, fieldValue(row.fields, field.field)) ?? ""),
    sortDescFirst: numericField(field),
  })),
]);

const layout = useListLayout(() => props.route, () => "catalog:" + props.kind);
const view = useGridView(() => "seikika.grid.v1:kind:" + props.kind, () => ({
  grouping: display.value.groupBy ? ["f:" + display.value.groupBy] : [],
  columnOrder: [],
  columnVisibility: {},
  pinned: ["name"],
  filters: [],
  match: "all",
  sorting: [],
}));
const { grouping, columnOrder, columnVisibility, pinned, filters, match, sorting } = view;

const query = ref(props.q);
watch(() => props.q, value => { query.value = value; });
watch(query, value => { if (value !== props.q) emit("search", value); });

const searched = computed(() => rows.value.filter(row => matches(query.value, row.name, row.id, row.summary)));
const filtered = computed(() => filterRows(searched.value, columns.value, filters.value, match.value));
const shown = computed(() => layout.value === "cards" ? filtered.value : searched.value);
const activeFilters = computed(() => filters.value.filter(f => columns.value.some(c => c.id === f.column) && (!filterNeedsValue(f.op) || (f.value ?? "").trim() !== "")).length);

// Cards show the facts the grid shows: its visible field columns, in its order, at most six.
const cardFields = computed<ShownField[]>(() => {
  const byId = new Map(display.value.fields.map(f => ["f:" + f.field, f]));
  const order = columnOrder.value.length ? columnOrder.value : columns.value.map(c => c.id);
  const visible = (id: string) => id in columnVisibility.value ? columnVisibility.value[id] !== false : columns.value.find(c => c.id === id)?.visible !== false;
  return order.filter(id => byId.has(id) && visible(id)).slice(0, 6).map(id => byId.get(id)!);
});

const limit = ref(48);
watch(() => [props.kind, query.value, filters.value], () => { limit.value = 48; }, { deep: true });
const paged = computed(() => filtered.value.slice(0, limit.value));
</script>

<template>
  <CollectionView v-model:layout="layout" v-model:query="query" :noun="kindNoun(data, kind)" :shown="shown.length" :total="rows.length" :search-label="'Search ' + kindNoun(data, kind) + ' by name'">
    <template #empty>
      <div class="empty">{{ query ? "No entities match “" + query + "”." : "No entities match the filter." }}</div>
      <button v-if="query" class="link" @click="query = ''">Clear search</button>
    </template>
    <template #cards>
      <p v-if="activeFilters" class="sub kind-filter-note">{{ plural(activeFilters, "grid filter") + " " + (activeFilters === 1 ? "applies" : "apply") + " here: " + fmt(filtered.length) + " of " + fmt(searched.length) + " shown. " }}<button class="link" @click="filters = []">Clear filters</button></p>
      <div class="cards kind-cards">
        <CatalogKindCard v-for="row in paged" :key="row.id" :data="data" :row="row" :facts="cardFields" />
      </div>
      <div v-if="filtered.length > paged.length" class="more"><button class="link" @click="limit = Infinity">{{ "Show all " + fmt(filtered.length) + " (" + fmt(filtered.length - paged.length) + " more)" }}</button></div>
      <p v-if="display.fields.length > cardFields.length" class="sub">{{ "Cards show the grid's first visible fields. Switch to the grid to choose them from " + plural(display.fields.length, "field") + "." }}</p>
    </template>
    <template #grid>
      <DataGrid v-model:grouping="grouping" v-model:column-order="columnOrder" v-model:column-visibility="columnVisibility" v-model:pinned="pinned"
        v-model:filters="filters" v-model:match="match" v-model:sorting="sorting"
        :columns="columns" :rows="searched" :row-key="row => row.id" :caption="kindTitle(data, kind)" :leaf-noun="kindNoun(data, kind)" height="min(75vh, 44rem)" />
    </template>
  </CollectionView>
</template>
