<script setup lang="ts" generic="T">
import { computed, nextTick, onMounted, ref, useId, watch } from "vue";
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
import { PopoverContent, PopoverPositioner, PopoverRoot, PopoverTitle, PopoverTrigger } from "@ark-ui/vue/popover";
import DataValue from "./DataValue.vue";
import GridColumnMenu, { type ColumnCommand } from "./GridColumnMenu.vue";
import GridFilterBuilder from "./GridFilterBuilder.vue";
import LevelBadge from "./LevelBadge.vue";
import Tooltip from "./Tooltip.vue";
import { keptInPlace } from "./place";
import { filterNeedsValue, filterRows, gridSort, type DataGridColumn, type DataGridFilter, type DataGridMatch, type DataGridSort } from "./data-grid";
import { summarize, summaryDetail, summaryText, type GridSummary } from "./grid-aggregate";

/** A row as the table engine sees it: the host's own type is restored at the edges (`rowKey`, slots). */
type GridRecord = Record<string, unknown>;

/**
 * Virtualized table for a catalog: grouped rows, column bands, a filter
 * builder, and a saved layout. Each column header has a menu to sort, filter,
 * group, move, pin and hide it; the Columns panel on the right does the same for
 * every column at once. A group row summarises each column over its rows: an
 * average and sum, a distribution of few values, or a count of distinct ones.
 * Cells stay real table elements. Rows outside the scrollport are not mounted.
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
  /** Leaves out the visible caption and the band of column groups, for a page that names the table itself. */
  compact?: boolean;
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
  /** Names this grid among those of its page, so that going back finds it scrolled as it was. */
  place?: string;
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
  /** Optional positive integer page size, applied after filtering and sorting. */
  pageSize?: number;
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
  pageSize: undefined,
  place: undefined,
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
  aggregate: (context: AggregationContext<typeof features, GridRecord>) => sumSeries(context.rows.map(row => context.getValue(row))),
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

function leaf(column: DataGridColumn<T>): ColumnDef<typeof features, GridRecord> {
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
  get data() { return filteredRows.value as ReadonlyArray<GridRecord>; },
  get columns() { return columnDefs.value; },
  getRowId: (row: GridRecord) => props.rowKey(row as T),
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

const modelRows = computed(() => table.getRowModel().rows);
const page = ref(1);
const pageSize = computed(() => {
  const requested = props.pageSize ?? 0;
  return Number.isSafeInteger(requested) && requested > 0 ? requested : 0;
});
const pageCount = computed(() => pageSize.value ? Math.max(1, Math.ceil(modelRows.value.length / pageSize.value)) : 1);
const start = computed(() => (page.value - 1) * pageSize.value);
const visibleRows = computed(() => pageSize.value ? modelRows.value.slice(start.value, start.value + pageSize.value) : modelRows.value);
function goToPage(value: number) {
  page.value = Math.min(pageCount.value, Math.max(1, Math.trunc(value) || 1));
  if (scroller.value) scroller.value.scrollTop = 0;
}
function editPage(event: Event) {
  const input = event.target as HTMLInputElement;
  goToPage(input.valueAsNumber);
  input.value = String(page.value);
}
watch([filteredRows, sorting, grouping, pageSize], () => {
  if (pageSize.value) goToPage(1);
});
watch(pageCount, count => { if (page.value > count) goToPage(count); });
/** Rows outside the scrollport are not mounted, so the reader's row is only there again once the scroll is. */
const seen = props.place ? keptInPlace(props.place + " row", { row: "", left: 0 }) : undefined;
onMounted(() => {
  const target = seen?.value;
  const at = target?.row ? visibleRows.value.findIndex(row => row.id === target.row) : -1;
  if (!target || (at < 0 && !target.left)) return;
  // By row and not by distance: the rows above it are only estimated until they were shown.
  void nextTick(() => {
    if (at >= 0) virtualizer.value.scrollToIndex(at, { align: "start" });
    if (scroller.value) scroller.value.scrollLeft = target.left;
  });
});
let settled: ReturnType<typeof setTimeout> | undefined;
function keepRow() {
  if (!seen) return;
  clearTimeout(settled);
  // Browsers limit how often a page may write to its history entry.
  settled = setTimeout(() => {
    const box = scroller.value;
    if (!box) return;
    const first = box.scrollTop > 0 ? virtualRows.value.find(item => item.end > box.scrollTop) : undefined;
    seen.value = { row: first ? visibleRows.value[first.index]?.id ?? "" : "", left: box.scrollLeft };
  }, 150);
}
const headerGroups = computed(() => props.compact ? table.getHeaderGroups().slice(-1) : table.getHeaderGroups());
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
function cellContext(columnId: string, row: T) {
  const column = meta(columnId);
  return column?.context?.(row);
}
/** The records under a group row. `getLeafRows` also returns the nested group rows. */
function leavesOf(row: Row<typeof features, GridRecord>) {
  return row.getLeafRows().filter(leafRow => !leafRow.getIsGrouped());
}
function groupText(row: Row<typeof features, GridRecord>) {
  const id = row.groupingColumnId;
  if (!id) return "";
  const column = meta(id);
  const leaves = leavesOf(row).map(leafRow => leafRow.original as T);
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
function groupColumn(row: Row<typeof features, GridRecord>) {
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

/** One segment of a group row's distribution bar. */
interface Segment { value: string; count: number; color: string }
/** What a group row shows in one column: the summary, its words, and its bar. */
interface Aggregate { summary: GridSummary; main: string; sub?: string; detail: string; segments: Segment[] }
const LEVEL_TONES = new Set(["none", "bronze", "silver", "gold"]);
const STATUS_TONES: Record<string, string> = { pass: "var(--pass)", fail: "var(--fail)", unknown: "var(--unknown)", warn: "var(--unknown)" };
function toneColor(tone: string | undefined, index: number) {
  if (tone && LEVEL_TONES.has(tone)) return `var(--${tone})`;
  if (tone && STATUS_TONES[tone]) return STATUS_TONES[tone];
  if (tone) return "var(--faint)";
  return `var(--color-category-${(index % 8) + 1})`;
}
// Group rows are rebuilt when the model changes, so a summary is kept per row object and column.
const aggregates = new WeakMap<object, Map<string, Aggregate | null>>();
function aggregateOf(row: Row<typeof features, GridRecord>, columnId: string): Aggregate | null {
  let byColumn = aggregates.get(row);
  if (!byColumn) aggregates.set(row, byColumn = new Map());
  if (byColumn.has(columnId)) return byColumn.get(columnId)!;
  const column = meta(columnId);
  const summary = column ? summarize(column, leavesOf(row).map(leafRow => leafRow.original as T)) : undefined;
  let result: Aggregate | null = null;
  if (summary) {
    const text = summaryText(summary);
    const segments: Segment[] = [];
    if (summary.kind === "distribution") {
      summary.buckets.forEach((bucket, index) => segments.push({ value: bucket.value, count: bucket.count, color: toneColor(bucket.tone, index) }));
      if (summary.empty) segments.push({ value: "empty", count: summary.empty, color: "var(--line)" });
    }
    result = { summary, main: text.main, sub: text.sub, detail: summaryDetail(summary, column!.header), segments };
  }
  byColumn.set(columnId, result);
  return result;
}
const columnsOpen = ref(false);
</script>

<template>
  <div class="data-grid">
    <div class="grid-toolbar">
      <button type="button" class="grid-filter-toggle" :aria-expanded="filtersOpen" :aria-controls="filtersOpen ? filterId : undefined" :data-active="activeFilters ? '' : undefined" @click="filtersOpen = !filtersOpen">
        Filter<template v-if="activeFilters"> · {{ activeFilters }}</template>
      </button>
      <p v-if="grouping.length" class="grid-chips"><span>Grouped by</span>
        <button v-for="id in grouping" :key="id" type="button" class="grid-chip" :aria-label="'Stop grouping by ' + headerOf(id)" @click="table.getColumn(id)?.toggleGrouping()">{{ headerOf(id) }} <span aria-hidden="true">×</span></button>
      </p>
      <p v-if="notice" role="status">{{ notice }}</p>
      <p class="grid-count" role="status">{{ leafNoun(rows.length) }}: <template v-if="pageSize && visibleRows.length">{{ (start + 1).toLocaleString() }}–{{ (start + visibleRows.length).toLocaleString() }}</template><template v-else>{{ visibleRows.length.toLocaleString() }}</template> of {{ rows.length.toLocaleString() }} rows<template v-if="filteredRows.length < rows.length"> · {{ filteredRows.length.toLocaleString() }} {{ filteredRows.length === 1 ? "matches" : "match" }} the filter</template></p>
      <PopoverRoot v-model:open="columnsOpen" :positioning="{ placement: 'bottom-end', gutter: 6 }" lazy-mount>
        <PopoverTrigger class="grid-columns-toggle" :data-active="pinning.length || grouping.length || orderedColumns.some(column => !columnVisible(column.id)) ? '' : undefined">
          <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="M2.5 3h11M2.5 8h11M2.5 13h11" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /><circle cx="5.5" cy="3" r="1.7" /><circle cx="10.5" cy="8" r="1.7" /><circle cx="6.5" cy="13" r="1.7" /></svg>
          Columns
        </PopoverTrigger>
        <PopoverPositioner class="grid-columns-positioner">
          <PopoverContent class="grid-columns-panel">
            <PopoverTitle class="grid-columns-title">Columns</PopoverTitle>
            <p class="grid-columns-hint">Show, order, pin to the start, or group rows by a column.</p>
            <ul>
              <li v-for="column in orderedColumns" :key="column.id" :data-hidden="columnVisible(column.id) ? undefined : ''">
                <label><input type="checkbox" :checked="columnVisible(column.id)" @change="toggleColumn(column.id, ($event.target as HTMLInputElement).checked)" /> <span>{{ column.header }}</span></label>
                <span class="grid-columns-actions">
                  <button type="button" :aria-label="'Move ' + column.header + ' earlier'" :disabled="order[0] === column.id" @click="moveColumn(column.id, -1)"><span aria-hidden="true">↑</span></button>
                  <button type="button" :aria-label="'Move ' + column.header + ' later'" :disabled="order.at(-1) === column.id" @click="moveColumn(column.id, 1)"><span aria-hidden="true">↓</span></button>
                  <button type="button" :aria-pressed="pinning.includes(column.id)" :aria-label="(pinning.includes(column.id) ? 'Unpin ' : 'Pin ') + column.header" @click="togglePin(column.id)">{{ pinning.includes(column.id) ? "Pinned" : "Pin" }}</button>
                  <button v-if="column.groupable !== false && column.aggregate !== 'sum-series'" type="button" :aria-pressed="grouping.includes(column.id)" :aria-label="(grouping.includes(column.id) ? 'Stop grouping by ' : 'Group by ') + column.header" @click="table.getColumn(column.id)?.toggleGrouping()">
                    {{ grouping.includes(column.id) ? "Grouped" : "Group" }}
                  </button>
                </span>
              </li>
            </ul>
          </PopoverContent>
        </PopoverPositioner>
      </PopoverRoot>
    </div>
    <GridFilterBuilder v-if="filtersOpen" :id="filterId" ref="builder" :columns="filterableColumns" :rows="rows" :filters="filterState" :match="matchState" @update:filters="setFilters" @update:match="setMatch" />
    <div ref="scroller" class="grid-scroll" tabindex="0" :aria-label="caption + ' rows'" :style="height === 'none' ? undefined : { maxBlockSize: height }" @scroll.passive="keepRow">
      <table :style="{ width: table.getTotalSize() + 'px' }">
        <caption :class="{ 'sk-sr': compact }">{{ caption }}</caption>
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
          <tr v-for="{ item, row } in renderedRows" :key="row.id" :ref="node => node && virtualizer.measureElement(node as Element)" :data-index="item.index"
            :data-group="row.getIsGrouped() ? (row.getIsExpanded() ? 'open' : 'closed') : undefined">
            <td v-for="cell in row.getVisibleCells()" :key="cell.id" :class="{ pin: cell.column.getIsPinned() }" :style="pinStyle(cell.column)">
              <div v-if="row.getIsGrouped() && cell.column.id === row.getVisibleCells()[0]?.column.id" class="group-label" :style="{ paddingInlineStart: Math.min(row.depth, 12) * .85 + 'rem' }">
                <span v-if="row.depth" class="grid-level">Level {{ row.depth + 1 }}. </span>
                <button type="button" class="group-toggle" :aria-expanded="row.getIsExpanded()" @click="row.toggleExpanded()">
                  <span class="group-chevron" aria-hidden="true"><svg viewBox="0 0 16 16" width="16" height="16"><path d="M6 3.5 10.5 8 6 12.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
                  <LevelBadge v-if="groupColumn(row)?.presentation === 'level' && isLevel(row.groupingValue)" :level="row.groupingValue" />
                  <span v-else-if="groupColumn(row)?.presentation === 'status'" class="seikika-status" :data-status="statusOf(groupColumn(row), leavesOf(row)[0]?.original as T)">{{ groupText(row) }}</span>
                  <span v-else class="group-name">{{ groupText(row) }}</span>
                  {{ " " }}<span class="group-count">{{ leavesOf(row).length.toLocaleString() }}<span class="sk-sr"> {{ leafNoun(leavesOf(row).length) }}</span></span>
                </button>
              </div>
              <template v-else-if="cell.getIsGrouped()">{{ groupText(row) }}</template>
              <Tooltip v-else-if="row.getIsGrouped() && !cell.getIsAggregated() && !cell.getIsPlaceholder() && aggregateOf(row, cell.column.id)" :text="aggregateOf(row, cell.column.id)!.detail" placement="bottom">
                <span class="grid-agg" tabindex="0" :data-kind="aggregateOf(row, cell.column.id)!.summary.kind">
                  <span v-if="aggregateOf(row, cell.column.id)!.segments.length" class="grid-agg-bar" aria-hidden="true">
                    <i v-for="(segment, index) in aggregateOf(row, cell.column.id)!.segments" :key="index" :style="{ flexGrow: segment.count, background: segment.color }"></i>
                  </span>
                  <span class="grid-agg-main" aria-hidden="true">{{ aggregateOf(row, cell.column.id)!.main }}</span>
                  <small v-if="aggregateOf(row, cell.column.id)!.sub" aria-hidden="true">{{ aggregateOf(row, cell.column.id)!.sub }}</small>
                  <span class="sk-sr">{{ aggregateOf(row, cell.column.id)!.detail }}</span>
                </span>
              </Tooltip>
              <template v-else-if="cell.getIsAggregated() || !row.getIsGrouped()">
                <span v-if="meta(cell.column.id)?.aggregate === 'sum-series'" class="grid-series" :role="seriesOf(cell.getValue()) ? 'img' : undefined" :aria-label="seriesOf(cell.getValue()) ? (meta(cell.column.id)?.seriesLabel || 'Counts') + ': ' + seriesOf(cell.getValue())!.join(', ') : 'No observations in this period'">
                  <template v-if="seriesOf(cell.getValue())"><i v-for="(n, index) in seriesOf(cell.getValue())" :key="index" :style="{ height: Math.min(n, 8) / 8 * 100 + '%' }"></i></template>
                  <template v-else>—</template>
                </span>
                <template v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.catalog">
                  <DataValue :value="meta(cell.column.id)!.catalog!(row.original as T)" :entity-href="meta(cell.column.id)?.catalogHref" />
                </template>
                <template v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.href">
                  <a v-if="meta(cell.column.id)?.href?.(row.original as T)" :href="meta(cell.column.id)!.href!(row.original as T)">{{ display(shown(cell.column.id, row.original as T)) }}</a>
                  <span v-else>{{ display(shown(cell.column.id, row.original as T)) }}</span>
                </template>
                <LevelBadge v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.presentation === 'level' && isLevel(shown(cell.column.id, row.original as T))" :level="shown(cell.column.id, row.original as T)" />
                <span v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.presentation === 'status' && shown(cell.column.id, row.original as T)" class="seikika-status" :data-status="statusOf(meta(cell.column.id), row.original as T)">{{ display(shown(cell.column.id, row.original as T)) }}</span>
                <time v-else-if="!row.getIsGrouped() && meta(cell.column.id)?.time?.(row.original as T)" :datetime="meta(cell.column.id)!.time!(row.original as T)">{{ display(shown(cell.column.id, row.original as T)) }}</time>
                <template v-else>{{ cell.getIsAggregated() && meta(cell.column.id)?.aggregate === "count" ? Number(cell.getValue()).toLocaleString() : display(shown(cell.column.id, row.original as T)) }}</template>
                <!-- Prefer path boundaries to splitting filenames. Keep the exact text for copying. -->
                <small v-if="!row.getIsGrouped() && cellContext(cell.column.id, row.original as T)">
                  <template v-for="(part, index) in cellContext(cell.column.id, row.original as T)?.split(/(?<=\/)/)" :key="index"><wbr v-if="index" />{{ part }}</template>
                </small>
              </template>
            </td>
          </tr>
          <tr v-if="padEnd" class="pad" aria-hidden="true"><td :colspan="leafColumns.length" :style="{ height: padEnd + 'px' }"></td></tr>
          <tr v-if="!visibleRows.length"><td :colspan="Math.max(leafColumns.length, 1)">No rows to show.</td></tr>
        </tbody>
      </table>
    </div>
    <nav v-if="pageSize && pageCount > 1" class="grid-pages" :aria-label="caption + ' pages'">
      <button type="button" class="sk-button" data-size="sm" :aria-disabled="page === 1" @click="page > 1 && goToPage(page - 1)">Previous</button>
      <label>Page <input type="number" min="1" :max="pageCount" :value="page" :aria-label="'Page of ' + pageCount" @change="editPage" @keydown.enter.prevent="editPage"> of {{ pageCount }}</label>
      <button type="button" class="sk-button" data-size="sm" :aria-disabled="page === pageCount" @click="page < pageCount && goToPage(page + 1)">Next</button>
    </nav>
  </div>
</template>

<style scoped>
.data-grid { min-width: 0; }
.grid-pages { display:flex; flex-wrap:wrap; gap:.5rem; align-items:center; margin-block-start:.5rem; }
.grid-pages input { inline-size:5ch; }
.grid-pages button[aria-disabled="true"] { opacity:.55; }
.grid-toolbar { display: flex; flex-wrap: wrap; gap: .5rem 1rem; align-items: center; margin-block-end: .5rem; }
.grid-count, .grid-toolbar p { color: var(--muted); font-size: .9em; margin: 0; }
.grid-columns-panel button, .head-cell button, tbody button {
  font: inherit; color: var(--accent); background: var(--card); border: 1px solid var(--line); border-radius: .35rem;
  min-block-size: 1.5rem; min-inline-size: 1.5rem; padding: .2rem .45rem; cursor: pointer;
}
/* Column settings: a panel over the table, opened from the right end of the toolbar. */
.grid-columns-toggle {
  margin-inline-start: auto; display: inline-flex; align-items: center; gap: .4rem;
  font: inherit; color: var(--fg); background: var(--card); border: 1px solid var(--line-strong); border-radius: .35rem;
  padding: .2rem .6rem; min-block-size: 2rem; cursor: pointer; font-weight: var(--font-weight-semibold, 650);
}
.grid-columns-toggle svg { fill: var(--card); stroke: currentColor; flex: none; }
.grid-columns-toggle svg circle { stroke-width: 1.4; }
.grid-columns-toggle[data-active] { color: var(--accent); border-color: var(--accent); }
.grid-columns-toggle[data-state="open"] { background: var(--tint); }
.grid-columns-positioner { z-index: var(--z-popover, 30); }
.grid-columns-panel {
  inline-size: min(24rem, calc(100vw - 2rem)); max-block-size: min(70vh, 34rem); overflow: auto;
  padding: .75rem; border: 1px solid var(--line); border-radius: var(--radius-md, .5rem);
  background: var(--card); color: var(--fg); box-shadow: var(--shadow-2, 0 8px 24px rgb(0 0 0 / .16)); font-size: var(--font-size-sm, .9em); outline: none;
}
.grid-columns-panel[data-state="open"] { animation: sk-fade-in var(--motion-duration-base, .15s) var(--motion-easing-standard, ease); }
.grid-columns-title { margin: 0; font-size: 1em; font-weight: var(--font-weight-semibold, 650); }
.grid-columns-hint { margin: .15rem 0 .6rem; color: var(--muted); }
.grid-columns-panel ul { list-style: none; margin: 0; padding: 0; display: grid; }
.grid-columns-panel li { display: flex; gap: .5rem; align-items: center; justify-content: space-between; padding: .25rem 0; border-top: 1px solid var(--line); }
.grid-columns-panel li[data-hidden] label span { color: var(--muted); }
.grid-columns-panel label { display: inline-flex; gap: .45rem; align-items: center; min-block-size: 1.75rem; min-inline-size: 0; flex: 1; cursor: pointer; }
.grid-columns-panel label span { overflow-wrap: anywhere; }
.grid-columns-actions { display: inline-flex; gap: .25rem; flex: none; }
.grid-columns-panel button[aria-pressed="true"] { background: var(--accent-bg, var(--tint)); border-color: var(--accent); }
.grid-columns-panel button:disabled { color: var(--faint); cursor: default; }
/* Positioned, so visually hidden text in a cell stays inside the scrollport instead of widening the page. */
.grid-scroll { position: relative; overflow: auto; border: 1px solid var(--line); border-radius: .5rem; background: var(--card); }
table { min-inline-size: 100%; border-collapse: separate; border-spacing: 0; font-variant-numeric: tabular-nums; }
caption { caption-side: top; text-align: start; font-weight: 650; padding: .55rem .7rem; }
th, td { border-bottom: 1px solid var(--line); padding: .4rem .55rem; text-align: start; vertical-align: middle; background: var(--card); }
thead th { position: sticky; top: 0; z-index: 2; background: var(--tint, var(--card)); font-weight: 500; color: var(--muted); }
th.pin, td.pin { position: sticky; z-index: 3; }
thead th.pin { z-index: 4; }
thead th { white-space: nowrap; }
.head-cell { display: flex; align-items: center; gap: .25rem; min-block-size: 1.5rem; }
.head-cell > button:first-child, .head-cell > span { flex: 1; text-align: start; background: transparent; border-color: transparent; color: inherit; white-space: nowrap; }
.head-cell .grip, .head-cell .resize { flex: none; padding: 0; inline-size: 1.5rem; block-size: 1.5rem; min-inline-size: 1.5rem; min-block-size: 1.5rem; border-color: transparent; background-color: transparent; color: var(--faint); opacity: .45; letter-spacing: -.2em; }
.head-cell .grip { opacity: 0; }
th:is(:hover, :focus-within) .resize, th:hover .grip { opacity: 1; }
.grip { cursor: grab; }
.resize { cursor: col-resize; background: linear-gradient(var(--line-strong), var(--line-strong)) center / 2px 60% no-repeat; }
thead th { font-size: var(--font-size-sm, .87em); font-weight: var(--font-weight-semibold, 650); letter-spacing: .01em; }
.head-cell > button:first-child:hover { color: var(--accent); }
tbody button { border-color: transparent; background: transparent; padding-inline: .2rem; font-weight: var(--font-weight-semibold, 650); }
tbody button:hover { background: var(--accent-bg, var(--tint)); }
tbody tr:hover > :is(td, th) { background: var(--tint); }
/* Group rows: tinted, with a large disclosure whose chevron turns when the group opens. */
tr[data-group] > td { background: var(--tint); border-bottom-color: var(--line-strong); }
tr[data-group="open"] > td { box-shadow: inset 0 -1px 0 var(--line-strong); }
.group-label { display: flex; align-items: center; }
tbody .group-toggle {
  display: inline-flex; align-items: center; gap: .5rem; min-block-size: 2rem; padding: .2rem .5rem .2rem .25rem;
  text-align: start; color: var(--fg); border: 1px solid transparent; border-radius: .4rem;
}
tbody .group-toggle:hover { background: var(--card); border-color: var(--line-strong); }
.group-chevron {
  flex: none; display: inline-grid; place-items: center; inline-size: 1.5rem; block-size: 1.5rem; border-radius: .3rem;
  color: var(--accent); background: var(--card); border: 1px solid var(--line-strong);
  transition: transform var(--motion-duration-fast, .12s) var(--motion-easing-standard, ease);
}
[aria-expanded="true"] > .group-chevron { transform: rotate(90deg); }
/* Break a group's name between words only, so the column widens to its longest word instead. */
td .group-label, td .group-label * { overflow-wrap: break-word; }
.group-count {
  flex: none; padding: 0 .45rem; border-radius: 999px; background: var(--card); border: 1px solid var(--line);
  color: var(--muted); font-size: .85em; font-weight: var(--font-weight-semibold, 650); font-variant-numeric: tabular-nums;
}
/* A group row's summary of one column: a bar for few values, words for numbers and many values. */
.grid-agg { display: grid; gap: .15rem; min-inline-size: 0; max-inline-size: 100%; border-radius: .25rem; cursor: default; color: var(--fg); font-size: .9em; }
.grid-agg:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.grid-agg-bar { display: flex; inline-size: min(100%, 7rem); block-size: .45rem; border-radius: 999px; overflow: hidden; gap: 1px; background: var(--line); }
.grid-agg-bar i { flex-basis: 0; min-inline-size: 3px; }
.grid-agg-main { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-weight: var(--font-weight-semibold, 650); }
.grid-agg[data-kind="empty"] .grid-agg-main { color: var(--faint); font-weight: 400; }
.grid-agg small { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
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
.head-cell > .sort-mark { color: var(--accent); flex: none; }
tbody th, td { overflow-wrap: anywhere; }
</style>
