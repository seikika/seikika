<script setup lang="ts" generic="T">
import { computed, nextTick, ref, useId, watch } from "vue";
import { useVirtualizer } from "@tanstack/vue-virtual";
import {
  aggregationFn_count,
  columnGroupingFeature,
  columnOrderingFeature,
  columnPinningFeature,
  columnResizingFeature,
  columnSizingFeature,
  columnVisibilityFeature,
  createExpandedRowModel,
  createGroupedRowModel,
  createSortedRowModel,
  rowAggregationFeature,
  rowExpandingFeature,
  rowSortingFeature,
  sortFn_alphanumeric,
  sortFn_text,
  tableFeatures,
  useTable,
  type AggregationContext,
  type ColumnDef,
  type Row,
  type Updater,
} from "@tanstack/vue-table";
import DataValue from "./DataValue.vue";
import GridColumnMenu, { type ColumnCommand } from "./GridColumnMenu.vue";
import GridFilterBuilder from "./GridFilterBuilder.vue";
import LevelBadge from "./LevelBadge.vue";
import { filterNeedsValue, filterRows, gridSort, type DataGridColumn, type DataGridFilter, type DataGridMatch, type DataGridSort } from "./data-grid";

/**
 * Virtualized table for a catalog: grouped rows, column bands, a filter
 * builder, and a saved layout. Each column header has a menu to sort, filter,
 * group, move, pin and hide it. Cells stay real table elements. Rows outside
 * the scrollport are not mounted.
 */
interface Props {
  /** Leaf columns, including those that start hidden. */
  columns: DataGridColumn<T>[];
  /** Leaf records. Group rows are derived from `grouping`. */
  rows: T[];
  /** Stable identity for a leaf record. */
  rowKey: (row: T) => string;
  /** Accessible name shown above the table. */
  caption: string;
  /** Ordered column ids to group by. */
  grouping?: string[];
  /** Leaf column order. An empty list keeps the declared order. */
  columnOrder?: string[];
  /** Explicit visibility. Missing ids use each column's `visible` flag. */
  columnVisibility?: Record<string, boolean>;
  /** Column ids pinned to the start edge. */
  pinned?: string[];
  /** Sort applied on the first render. Header clicks replace it. */
  initialSort?: DataGridSort[];
  /** Current sort. Bind it with `v-model:sorting` to keep it; it then replaces `initialSort`. */
  sorting?: DataGridSort[];
  /** Filter conditions. Bind with `v-model:filters` to keep them. */
  filters?: DataGridFilter[];
  /** Whether a row must meet every filter condition or any of them. */
  match?: DataGridMatch;
  /** Plural noun for the leaf total in the status line. */
  leafNoun?: string;
  /** Scrollport block size. Virtualization measures rows inside it. */
  height?: string;
}
const props = withDefaults(defineProps<Props>(), {
  grouping: () => [],
  columnOrder: () => [],
  columnVisibility: () => ({}),
  pinned: () => [],
  initialSort: () => [],
  sorting: undefined,
  filters: () => [],
  match: "all",
  leafNoun: "entities",
  height: "min(70vh, 32rem)",
});
const emit = defineEmits<{
  "update:grouping": [value: string[]];
  "update:columnOrder": [value: string[]];
  "update:columnVisibility": [value: Record<string, boolean>];
  "update:pinned": [value: string[]];
  "update:sorting": [value: DataGridSort[]];
  "update:filters": [value: DataGridFilter[]];
  "update:match": [value: DataGridMatch];
}>();

const features = tableFeatures({
  columnGroupingFeature,
  columnOrderingFeature,
  columnPinningFeature,
  columnResizingFeature,
  columnSizingFeature,
  columnVisibilityFeature,
  rowAggregationFeature,
  rowExpandingFeature,
  rowSortingFeature,
  groupedRowModel: createGroupedRowModel(),
  expandedRowModel: createExpandedRowModel(),
  sortedRowModel: createSortedRowModel(),
  aggregationFns: { count: aggregationFn_count },
  sortFns: { alphanumeric: sortFn_alphanumeric, text: sortFn_text },
});

const seriesAggregation = {
  aggregate: (context: AggregationContext<typeof features, Record<string, any>>) => sumSeries(context.rows.map(row => context.getValue(row))),
  merge: (context: { subRowResults: ReadonlyArray<unknown> }) => sumSeries(context.subRowResults),
};

function sumSeries(values: ReadonlyArray<unknown>) {
  const totals = [0, 0, 0, 0, 0, 0, 0];
  let any = false;
  for (const value of values) {
    if (!Array.isArray(value)) continue;
    any = true;
    for (let i = 0; i < totals.length; i++) totals[i] += Number(value[i] ?? 0);
  }
  return any ? totals : undefined;
}

function apply<TValue>(current: TValue, updater: Updater<TValue>) {
  return typeof updater === "function" ? (updater as (old: TValue) => TValue)(current) : updater;
}

const order = ref<string[]>([]);
const visibility = ref<Record<string, boolean>>({});
const pinning = ref<string[]>([]);
const grouping = ref<string[]>([]);
const sorting = ref<{ id: string; desc: boolean }[]>(
  (props.sorting ?? props.initialSort).map(item => ({ id: item.id, desc: item.desc === true })),
);
watch(() => props.sorting, value => {
  if (value) sorting.value = value.map(item => ({ id: item.id, desc: item.desc === true }));
});
const filterState = ref<DataGridFilter[]>(props.filters.slice());
const matchState = ref<DataGridMatch>(props.match);
watch(() => props.filters, value => { filterState.value = value.slice(); });
watch(() => props.match, value => { matchState.value = value; });
const filtersOpen = ref(false);
const builder = ref<{ add: (column?: string) => Promise<void>; focus: (index: number) => void } | null>(null);
function setFilters(value: DataGridFilter[]) {
  filterState.value = value;
  emit("update:filters", value);
}
function setMatch(value: DataGridMatch) {
  matchState.value = value;
  emit("update:match", value);
}
const filterableColumns = computed(() => props.columns.filter(column => column.filterable !== false && column.aggregate !== "sum-series"));
const filteredRows = computed(() => filterRows(props.rows, props.columns, filterState.value, matchState.value));
const filterId = useId();
// A condition still waiting for its value matches every row, so it does not count.
const activeFilters = computed(() => filterState.value.filter(filter => props.columns.some(column => column.id === filter.column) && (!filterNeedsValue(filter.op) || (filter.value ?? "").trim() !== "")).length);
function leafNoun(count: number) {
  const plural = props.leafNoun;
  if (count === 1) {
    if (plural === "entities") return "entity";
    if (plural.endsWith("s")) return plural.slice(0, -1);
  }
  return plural;
}
const expanded = ref<true | Record<string, boolean>>({});
const sizing = ref<Record<string, number>>({});
const notice = ref("");
const dragId = ref("");
const scroller = ref<HTMLElement | null>(null);

function declaredOrder() {
  return props.columns.map(column => column.id);
}
function reconcileOrder(requested: string[]) {
  const ids = declaredOrder();
  const known = new Set(ids);
  const kept = requested.filter(id => known.has(id));
  return [...kept, ...ids.filter(id => !kept.includes(id))];
}
function reconcileVisibility(requested: Record<string, boolean>) {
  const next: Record<string, boolean> = {};
  for (const column of props.columns) {
    if (Object.hasOwn(requested, column.id)) next[column.id] = requested[column.id] !== false;
    else if (column.visible === false) next[column.id] = false;
  }
  return next;
}

watch(() => [props.columns, props.columnOrder] as const, () => {
  order.value = reconcileOrder(props.columnOrder.length ? props.columnOrder : order.value);
}, { immediate: true });
watch(() => [props.columns, props.columnVisibility] as const, () => {
  visibility.value = reconcileVisibility(props.columnVisibility);
}, { immediate: true });
watch(() => [props.columns, props.pinned] as const, () => {
  const known = new Set(declaredOrder());
  pinning.value = props.pinned.filter(id => known.has(id));
}, { immediate: true });
watch(() => props.grouping, value => {
  const known = new Set(declaredOrder());
  grouping.value = value.filter(id => known.has(id));
}, { immediate: true });

const columnById = computed(() => new Map(props.columns.map(column => [column.id, column])));
const orderedColumns = computed(() => order.value.flatMap(id => {
  const column = columnById.value.get(id);
  return column ? [column] : [];
}));

function leaf(column: DataGridColumn<T>): ColumnDef<typeof features, Record<string, any>> {
  const sort = gridSort(column);
  return {
    id: column.id,
    accessorFn: row => sort.accessorFn(row as T),
    getGroupingValue: column.groupKey
      ? row => column.groupKey!(row as T)
      : column.sortValue
        ? row => column.value(row as T)
        : undefined,
    header: column.header,
    enableGrouping: column.groupable !== false && column.aggregate !== "sum-series",
    enableSorting: column.aggregate !== "sum-series",
    sortDescFirst: column.sortDescFirst === true,
    sortUndefined: sort.sortUndefined,
    sortFn: sort.sortFn,
    aggregationFn: column.aggregate === "count" ? "count" : column.aggregate === "sum-series" ? seriesAggregation : undefined,
    maxAggregationDepth: 8,
    size: column.size ?? 160,
    minSize: 96,
    meta: column,
  };
}

const columnDefs = computed(() => {
  // Without header bands, one header row: a band repeating each leaf's own header says nothing.
  if (!orderedColumns.value.some(column => column.group)) return orderedColumns.value.map(leaf);
  const chunks: { group: string; columns: DataGridColumn<T>[] }[] = [];
  for (const column of orderedColumns.value) {
    const group = column.group ?? column.header;
    const last = chunks.at(-1);
    if (last?.group === group) last.columns.push(column);
    else chunks.push({ group, columns: [column] });
  }
  return chunks.map(chunk => ({
    id: `group:${chunk.group}:${chunk.columns[0].id}`,
    header: chunk.group,
    columns: chunk.columns.map(leaf),
  }));
});

const table = useTable({
  features,
  get data() { return filteredRows.value as ReadonlyArray<Record<string, any>>; },
  get columns() { return columnDefs.value; },
  getRowId: (row: Record<string, any>) => props.rowKey(row as T),
  groupedColumnMode: false,
  enableColumnResizing: true,
  columnResizeMode: "onChange",
  autoResetExpanded: false,
  state: {
    get grouping() { return grouping.value; },
    get sorting() { return sorting.value; },
    get expanded() { return expanded.value; },
    get columnVisibility() { return visibility.value; },
    get columnOrder() { return order.value; },
    get columnPinning() { return { start: pinning.value, end: [] }; },
    get columnSizing() { return sizing.value; },
  },
  onGroupingChange: updater => {
    grouping.value = apply(grouping.value, updater);
    emit("update:grouping", grouping.value);
  },
  onSortingChange: updater => {
    sorting.value = apply(sorting.value, updater);
    emit("update:sorting", sorting.value.map(item => ({ ...item })));
  },
  onExpandedChange: updater => { expanded.value = apply(expanded.value, updater); },
  onColumnVisibilityChange: updater => {
    visibility.value = apply(visibility.value, updater);
    emit("update:columnVisibility", { ...visibility.value });
  },
  onColumnOrderChange: updater => {
    order.value = reconcileOrder(apply(order.value, updater));
    emit("update:columnOrder", order.value);
  },
  onColumnPinningChange: updater => {
    const next = apply({ start: pinning.value, end: [] as string[] }, updater);
    pinning.value = next.start ?? [];
    emit("update:pinned", pinning.value);
  },
  onColumnSizingChange: updater => { sizing.value = apply(sizing.value, updater); },
});

const visibleRows = computed(() => table.getRowModel().rows);
const headerGroups = computed(() => table.getHeaderGroups());
const leafColumns = computed(() => table.getVisibleLeafColumns());
const virtualizer = useVirtualizer(computed(() => ({
  count: visibleRows.value.length,
  getScrollElement: () => scroller.value,
  estimateSize: () => 44,
  overscan: 12,
  getItemKey: (index: number) => visibleRows.value[index]?.id ?? index,
})));
const virtualRows = computed(() => virtualizer.value.getVirtualItems());
const padStart = computed(() => virtualRows.value[0]?.start ?? 0);
const padEnd = computed(() => {
  const items = virtualRows.value;
  if (!items.length) return 0;
  return virtualizer.value.getTotalSize() - items[items.length - 1].end;
});
const renderedRows = computed(() => virtualRows.value.flatMap(item => {
  const row = visibleRows.value[item.index];
  return row ? [{ item, row }] : [];
}));

function meta(columnId: string) {
  return columnById.value.get(columnId);
}
function shown(columnId: string, row: T) {
  return meta(columnId)?.value(row);
}
function groupText(row: Row<typeof features, Record<string, any>>) {
  const id = row.groupingColumnId;
  if (!id) return "";
  const column = meta(id);
  const leaves = row.getLeafRows().map(leafRow => leafRow.original as T);
  if (column?.groupLabel) return column.groupLabel(row.groupingValue, leaves);
  if (column && leaves.length) {
    const value = column.value(leaves[0]);
    return value == null || value === "" ? "Unassigned" : String(value);
  }
  return row.groupingValue == null || row.groupingValue === "" ? "Unassigned" : String(row.groupingValue);
}
function display(value: unknown) {
  if (value == null || value === "") return "—";
  return String(value);
}
function groupColumn(row: Row<typeof features, Record<string, any>>) {
  const id = row.groupingColumnId;
  return id ? meta(id) : undefined;
}
function isLevel(value: unknown) {
  return typeof value === "string" && value !== "" && value !== "not scored";
}
function statusOf(column: DataGridColumn<T> | undefined, row: T | undefined) {
  if (!column || !row) return "unknown";
  return column.status?.(row) || "unknown";
}
function seriesOf(value: unknown) {
  return Array.isArray(value) && value.some(Boolean) ? value.map(Number) : undefined;
}
function sortLabel(columnId: string) {
  const sorted = sorting.value.find(item => item.id === columnId);
  return sorted ? (sorted.desc ? "descending" : "ascending") : "none";
}
function pinStyle(column: { getIsPinned: () => false | "start" | "end"; getStart: (position?: "start" | "end") => number; getAfter: (position?: "start" | "end") => number }) {
  const pinned = column.getIsPinned();
  if (pinned === "start") return { left: column.getStart("start") + "px" };
  if (pinned === "end") return { right: column.getAfter("end") + "px" };
  return {};
}
function moveColumn(id: string, delta: number) {
  const next = order.value.slice();
  const index = next.indexOf(id);
  const target = index + delta;
  if (index < 0 || target < 0 || target >= next.length) return;
  const [item] = next.splice(index, 1);
  next.splice(target, 0, item);
  order.value = next;
  emit("update:columnOrder", next);
}
function dropColumn(targetId: string) {
  const from = dragId.value;
  dragId.value = "";
  if (!from || from === targetId) return;
  const next = order.value.filter(id => id !== from);
  const index = next.indexOf(targetId);
  next.splice(index < 0 ? next.length : index, 0, from);
  order.value = next;
  emit("update:columnOrder", next);
}
function toggleColumn(id: string, show: boolean) {
  const visible = leafColumns.value.map(column => column.id);
  if (!show && visible.length === 1 && visible[0] === id) {
    notice.value = "Keep at least one column visible.";
    return;
  }
  notice.value = "";
  table.getColumn(id)?.toggleVisibility(show);
}
function togglePin(id: string) {
  const column = table.getColumn(id);
  if (!column) return;
  column.pin(column.getIsPinned() === "start" ? false : "start");
}
function columnVisible(id: string) {
  return visibility.value[id] !== false;
}
/** Moves a column past its visible neighbour, so hidden columns never swallow a move. */
function moveVisible(id: string, delta: -1 | 1) {
  const visible = order.value.filter(columnVisible);
  const neighbour = visible[visible.indexOf(id) + delta];
  if (!neighbour) return;
  const next = order.value.filter(other => other !== id);
  const at = next.indexOf(neighbour);
  next.splice(delta < 0 ? at : at + 1, 0, id);
  order.value = next;
  emit("update:columnOrder", next);
}
async function openFilter(id?: string) {
  filtersOpen.value = true;
  await nextTick();
  if (id && filterState.value.some(filter => filter.column === id)) {
    const index = filterState.value.findIndex(filter => filter.column === id);
    builder.value?.focus(index);
    return;
  }
  await builder.value?.add(id);
}
function columnCommand(id: string, command: ColumnCommand) {
  const column = table.getColumn(id);
  if (!column) return;
  if (command === "sort-asc") column.toggleSorting(false);
  else if (command === "sort-desc") column.toggleSorting(true);
  else if (command === "sort-clear") column.clearSorting();
  else if (command === "filter") void openFilter(id);
  else if (command === "group" || command === "ungroup") column.toggleGrouping();
  else if (command === "left") moveVisible(id, -1);
  else if (command === "right") moveVisible(id, 1);
  else if (command === "pin" || command === "unpin") togglePin(id);
  else if (command === "hide") toggleColumn(id, false);
}
function headerOf(id: string) {
  return columnById.value.get(id)?.header ?? id;
}
</script>

<template>
  <div class="data-grid">
    <div class="grid-toolbar">
      <details class="columns">
        <summary>Columns</summary>
        <ul>
          <li v-for="column in orderedColumns" :key="column.id">
            <label><input type="checkbox" :checked="columnVisible(column.id)" @change="toggleColumn(column.id, ($event.target as HTMLInputElement).checked)" /> {{ column.header }}</label>
            <button type="button" :aria-label="'Move ' + column.header + ' earlier'" :disabled="order[0] === column.id" @click="moveColumn(column.id, -1)">←</button>
            <button type="button" :aria-label="'Move ' + column.header + ' later'" :disabled="order.at(-1) === column.id" @click="moveColumn(column.id, 1)">→</button>
            <button type="button" :aria-pressed="pinning.includes(column.id)" :aria-label="(pinning.includes(column.id) ? 'Unpin ' : 'Pin ') + column.header" @click="togglePin(column.id)">{{ pinning.includes(column.id) ? "Pinned" : "Pin" }}</button>
            <button v-if="column.groupable !== false && column.aggregate !== 'sum-series'" type="button" :aria-pressed="grouping.includes(column.id)" @click="table.getColumn(column.id)?.toggleGrouping()">
              {{ grouping.includes(column.id) ? "Grouped" : "Group" }}
            </button>
          </li>
        </ul>
      </details>
      <button type="button" class="grid-filter-toggle" :aria-expanded="filtersOpen" :aria-controls="filtersOpen ? filterId : undefined" :data-active="activeFilters ? '' : undefined" @click="filtersOpen = !filtersOpen">
        Filter<template v-if="activeFilters"> · {{ activeFilters }}</template>
      </button>
      <p v-if="grouping.length" class="grid-chips"><span>Grouped by</span>
        <button v-for="id in grouping" :key="id" type="button" class="grid-chip" :aria-label="'Stop grouping by ' + headerOf(id)" @click="table.getColumn(id)?.toggleGrouping()">{{ headerOf(id) }} <span aria-hidden="true">×</span></button>
      </p>
      <p v-if="notice" role="status">{{ notice }}</p>
      <p class="grid-count" role="status">{{ leafNoun(rows.length) }}: {{ visibleRows.length.toLocaleString() }} of {{ rows.length.toLocaleString() }} rows<template v-if="filteredRows.length < rows.length"> · {{ filteredRows.length.toLocaleString() }} match the filter</template></p>
    </div>
    <GridFilterBuilder v-if="filtersOpen" :id="filterId" ref="builder" :columns="filterableColumns" :rows="rows" :filters="filterState" :match="matchState" @update:filters="setFilters" @update:match="setMatch" />
    <div ref="scroller" class="grid-scroll" tabindex="0" :aria-label="caption + ' rows'" :style="height === 'none' ? undefined : { maxBlockSize: height }">
      <table :style="{ width: table.getTotalSize() + 'px' }">
        <caption>{{ caption }}</caption>
        <thead>
          <tr v-for="headerGroup in headerGroups" :key="headerGroup.id">
            <th v-for="header in headerGroup.headers" :key="header.id" :colspan="header.colSpan" :aria-sort="header.column.getCanSort() && !header.isPlaceholder ? sortLabel(header.column.id) : undefined" :class="{ pin: header.column.getIsPinned() }" :style="{ width: header.getSize() + 'px', ...pinStyle(header.column) }">
              <div v-if="!header.isPlaceholder" class="head-cell" @dragover.prevent @drop="dropColumn(header.column.id)">
                <button v-if="header.column.getCanSort()" type="button" @click="header.column.toggleSorting()">{{ header.column.columnDef.header }}</button>
                <span v-else>{{ header.column.columnDef.header }}</span>
                <span v-if="header.column.getIsSorted()" class="sort-mark" aria-hidden="true">{{ header.column.getIsSorted() === "desc" ? "↓" : "↑" }}</span>
                <span v-if="!header.column.columns?.length" class="grip" draggable="true" aria-hidden="true" title="Drag to move" @dragstart="dragId = header.column.id">⋮⋮</span>
                <GridColumnMenu v-if="!header.column.columns?.length" :header="String(header.column.columnDef.header)" :sort="header.column.getIsSorted()" :can-sort="header.column.getCanSort()"
                  :can-group="header.column.getCanGroup()" :grouped="grouping.includes(header.column.id)" :can-filter="filterableColumns.some(column => column.id === header.column.id)"
                  :filtered="filterState.some(filter => filter.column === header.column.id)" :pinned="pinning.includes(header.column.id)"
                  :first="leafColumns[0]?.id === header.column.id" :last="leafColumns.at(-1)?.id === header.column.id" :can-hide="leafColumns.length > 1"
                  @command="columnCommand(header.column.id, $event)" />
                <button v-if="header.column.getCanResize()" type="button" class="resize" :aria-label="'Resize ' + header.column.columnDef.header" @mousedown="header.getResizeHandler()($event)" @touchstart="header.getResizeHandler()($event)"></button>
              </div>
            </th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="padStart" class="pad" aria-hidden="true"><td :colspan="leafColumns.length" :style="{ height: padStart + 'px' }"></td></tr>
          <tr v-for="{ item, row } in renderedRows" :key="row.id" :ref="node => node && virtualizer.measureElement(node as Element)" :data-index="item.index">
            <td v-for="cell in row.getVisibleCells()" :key="cell.id" :class="{ pin: cell.column.getIsPinned() }" :style="pinStyle(cell.column)">
              <div v-if="row.getIsGrouped() && cell.column.id === row.getVisibleCells()[0]?.column.id" class="group-label" :style="{ paddingInlineStart: Math.min(row.depth, 12) * .85 + 'rem' }">
                <span v-if="row.depth" class="grid-level">Level {{ row.depth + 1 }}. </span>
                <button type="button" :aria-expanded="row.getIsExpanded()" :aria-label="groupText(row)" @click="row.toggleExpanded()">
                  <span aria-hidden="true">{{ row.getIsExpanded() ? "▾" : "▸" }}</span>
                  <LevelBadge v-if="groupColumn(row)?.presentation === 'level' && isLevel(row.groupingValue)" :level="row.groupingValue" />
                  <span v-else-if="groupColumn(row)?.presentation === 'status'" class="seikika-status" :data-status="statusOf(groupColumn(row), row.getLeafRows()[0]?.original as T)">{{ groupText(row) }}</span>
                  <template v-else> {{ groupText(row) }}</template>
                  <span class="group-count"> · {{ row.getLeafRows().length.toLocaleString() }}</span>
                </button>
              </div>
              <template v-else-if="cell.getIsGrouped()">{{ groupText(row) }}</template>
              <template v-else-if="cell.getIsAggregated() || !row.getIsGrouped()">
                <span v-if="meta(cell.column.id)?.aggregate === 'sum-series'" class="grid-series" :role="seriesOf(cell.getValue()) ? 'img' : undefined" :aria-label="seriesOf(cell.getValue()) ? (meta(cell.column.id)?.seriesLabel || 'Counts') + ': ' + seriesOf(cell.getValue())!.join(', ') : 'No observations in this period'">
                  <template v-if="seriesOf(cell.getValue())"><i v-for="(n, index) in seriesOf(cell.getValue())" :key="index" :style="{ height: Math.min(n, 8) / 8 * 100 + '%' }"></i></template>
                  <template v-else>—</template>
                </span>
                <template v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.catalog">
                  <DataValue :value="meta(cell.column.id)!.catalog!(row.original as T)" :entity-href="meta(cell.column.id)?.catalogHref" />
                  <small v-if="meta(cell.column.id)?.context?.(row.original as T)">{{ meta(cell.column.id)!.context!(row.original as T) }}</small>
                </template>
                <template v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.href">
                  <a v-if="meta(cell.column.id)?.href?.(row.original as T)" :href="meta(cell.column.id)!.href!(row.original as T)">{{ display(shown(cell.column.id, row.original as T)) }}</a>
                  <span v-else>{{ display(shown(cell.column.id, row.original as T)) }}</span>
                  <small v-if="meta(cell.column.id)?.context?.(row.original as T)">{{ meta(cell.column.id)!.context!(row.original as T) }}</small>
                </template>
                <LevelBadge v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.presentation === 'level' && isLevel(shown(cell.column.id, row.original as T))" :level="shown(cell.column.id, row.original as T)" />
                <span v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.presentation === 'status' && shown(cell.column.id, row.original as T)" class="seikika-status" :data-status="statusOf(meta(cell.column.id), row.original as T)">{{ display(shown(cell.column.id, row.original as T)) }}</span>
                <time v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.time?.(row.original as T)" :datetime="meta(cell.column.id)!.time!(row.original as T)">{{ display(shown(cell.column.id, row.original as T)) }}</time>
                <template v-else>{{ cell.getIsAggregated() && meta(cell.column.id)?.aggregate === "count" ? Number(cell.getValue()).toLocaleString() : display(shown(cell.column.id, row.original as T)) }}</template>
              </template>
            </td>
          </tr>
          <tr v-if="padEnd" class="pad" aria-hidden="true"><td :colspan="leafColumns.length" :style="{ height: padEnd + 'px' }"></td></tr>
          <tr v-if="!visibleRows.length"><td :colspan="Math.max(leafColumns.length, 1)">No rows to show.</td></tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<style scoped>
.data-grid { min-width: 0; }
.grid-toolbar { display: flex; flex-wrap: wrap; gap: .5rem 1rem; align-items: flex-start; margin-block-end: .5rem; }
.grid-count, .columns, .grid-toolbar p { color: var(--muted); font-size: .9em; margin: 0; }
.columns summary, .columns button, .head-cell button, tbody button {
  font: inherit; color: var(--accent); background: var(--card); border: 1px solid var(--line); border-radius: .35rem;
  min-block-size: 1.5rem; min-inline-size: 1.5rem; padding: .2rem .45rem; cursor: pointer;
}
.columns summary { display: inline-block; }
.columns ul { list-style: none; margin: .45rem 0 0; padding: 0; display: grid; gap: .35rem; }
.columns li { display: flex; flex-wrap: wrap; gap: .35rem; align-items: center; }
.columns label { display: inline-flex; gap: .35rem; align-items: center; min-block-size: 1.5rem; }
.grid-scroll { overflow: auto; border: 1px solid var(--line); border-radius: .5rem; background: var(--card); }
table { border-collapse: separate; border-spacing: 0; font-variant-numeric: tabular-nums; }
caption { caption-side: top; text-align: start; font-weight: 650; padding: .55rem .7rem; }
th, td { border-bottom: 1px solid var(--line); padding: .4rem .55rem; text-align: start; vertical-align: middle; background: var(--card); }
thead th { position: sticky; top: 0; z-index: 2; background: var(--tint, var(--card)); font-weight: 500; color: var(--muted); }
th.pin, td.pin { position: sticky; z-index: 3; }
thead th.pin { z-index: 4; }
thead th { white-space: nowrap; }
.head-cell { display: flex; align-items: center; gap: .25rem; min-block-size: 1.5rem; }
.head-cell > button:first-child, .head-cell > span { flex: 1; text-align: start; background: transparent; border-color: transparent; color: inherit; white-space: nowrap; }
.head-cell .grip, .head-cell .resize { flex: none; padding: 0; inline-size: 1.25rem; block-size: 1.5rem; min-inline-size: 1.25rem; min-block-size: 1.5rem; border-color: transparent; background-color: transparent; color: var(--faint); opacity: .45; letter-spacing: -.2em; }
.head-cell .grip { opacity: 0; }
th:is(:hover, :focus-within) .resize, th:hover .grip { opacity: 1; }
.grip { cursor: grab; }
.resize { cursor: col-resize; background: linear-gradient(var(--line-strong), var(--line-strong)) center / 2px 60% no-repeat; }
thead th { font-size: var(--font-size-sm, .87em); font-weight: var(--font-weight-semibold, 650); letter-spacing: .01em; }
.head-cell > button:first-child:hover { color: var(--accent); }
tbody button { border-color: transparent; background: transparent; padding-inline: .2rem; font-weight: var(--font-weight-semibold, 650); }
tbody button:hover { background: var(--accent-bg, var(--tint)); }
tbody tr:hover > :is(td, th) { background: var(--tint); }
.columns summary { color: var(--fg); border-color: var(--line-strong); font-weight: var(--font-weight-semibold, 650); }
.group-label button { text-align: start; }
.grid-level { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
small { display: block; color: var(--muted); font-weight: 400; }
.grid-series { display: inline-flex; inline-size: 4rem; block-size: 1.25rem; gap: 2px; align-items: flex-end; }
.grid-series i { flex: 1; background: var(--accent); min-block-size: 2px; }
.pad td { padding: 0; border: 0; line-height: 0; }
.grid-filter-toggle { font: inherit; color: var(--fg); background: var(--card); border: 1px solid var(--line-strong); border-radius: .35rem; padding: .2rem .55rem; cursor: pointer; font-weight: var(--font-weight-semibold, 650); }
.grid-filter-toggle[data-active] { color: var(--accent); border-color: var(--accent); }
.grid-chips { display: inline-flex; flex-wrap: wrap; gap: .35rem; align-items: center; }
.grid-chip { font: inherit; color: var(--fg); background: var(--tint); border: 1px solid var(--line); border-radius: 999px; padding: .05rem .55rem; cursor: pointer; }
.grid-chip:hover { border-color: var(--line-strong); }
.sort-mark { color: var(--accent); flex: none; }
.group-count { color: var(--muted); font-weight: 400; }
tbody th, td { overflow-wrap: anywhere; }
</style>
