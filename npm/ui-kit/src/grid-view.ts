import { computed, onMounted, ref, watch, type Ref } from "vue";
import type { DataGridFilter, DataGridFilterOp, DataGridMatch, DataGridSort } from "./data-grid";

/** Column layout a reader can keep for one portal view. */
export interface GridView {
  /** Ordered column ids to group by. */
  grouping: string[];
  /** Leaf column order. Empty keeps the declared order. */
  columnOrder: string[];
  /** Explicit visibility. An empty map uses each column's own flag. */
  columnVisibility: Record<string, boolean>;
  /** Column ids pinned to the start edge. */
  pinned: string[];
  /** Filter conditions. Optional, so a saved view from before filters still reads. */
  filters?: DataGridFilter[];
  /** Whether rows must match every condition or any. */
  match?: DataGridMatch;
  /** Sort order, first key first. */
  sorting?: DataGridSort[];
}

const OP_NAMES = new Set<DataGridFilterOp>([
  "contains", "not-contains", "is", "is-not", "empty", "not-empty", "eq", "ne", "gt", "gte", "lt", "lte", "true", "false", "at-least", "below",
]);

function filters(value: unknown): DataGridFilter[] | undefined {
  if (!Array.isArray(value)) return;
  return value.flatMap(item => {
    if (!item || typeof item !== "object" || typeof item.column !== "string" || !OP_NAMES.has(item.op)) return [];
    const filter: DataGridFilter = { column: item.column, op: item.op };
    if (typeof item.value === "string") filter.value = item.value;
    return [filter];
  });
}

function sorts(value: unknown): DataGridSort[] | undefined {
  if (!Array.isArray(value)) return;
  return value.flatMap(item => item && typeof item === "object" && typeof item.id === "string"
    ? [{ id: item.id, desc: item.desc === true }]
    : []);
}

function strings(value: unknown) {
  return Array.isArray(value) ? value.filter((item): item is string => typeof item === "string") : undefined;
}

/** Reads a saved layout. Returns undefined when storage is missing or unreadable. */
export function readGridView(key: string): Partial<GridView> | undefined {
  if (typeof localStorage === "undefined") return;
  try {
    const saved = JSON.parse(localStorage.getItem(key) || "null");
    if (!saved || typeof saved !== "object") return;
    const view: Partial<GridView> = {};
    const grouping = strings(saved.grouping);
    const columnOrder = strings(saved.columnOrder);
    const pinned = strings(saved.pinned);
    if (grouping) view.grouping = grouping;
    if (columnOrder) view.columnOrder = columnOrder;
    if (pinned) view.pinned = pinned;
    const savedFilters = filters(saved.filters);
    if (savedFilters) view.filters = savedFilters;
    if (saved.match === "all" || saved.match === "any") view.match = saved.match;
    const sorting = sorts(saved.sorting);
    if (sorting) view.sorting = sorting;
    if (saved.columnVisibility && typeof saved.columnVisibility === "object") {
      view.columnVisibility = Object.fromEntries(Object.entries(saved.columnVisibility).filter((entry): entry is [string, boolean] => typeof entry[1] === "boolean"));
    }
    return view;
  } catch {
    return;
  }
}

/** Writes a layout. Storage failures leave the on-screen view usable. */
export function writeGridView(key: string, view: GridView) {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(key, JSON.stringify(view));
  } catch {
    // Private mode and blocked storage still leave the current view usable.
  }
}

/**
 * Keeps a grid layout for one storage key.
 *
 * The first render uses `defaults`, including on the server. The saved layout
 * replaces it after mount, so a published page does not hydrate a mismatch.
 */
export function useGridView(storageKey: () => string, defaults: () => GridView) {
  const grouping = ref<string[]>([]);
  const columnOrder = ref<string[]>([]);
  const columnVisibility = ref<Record<string, boolean>>({});
  const pinned = ref<string[]>([]);
  const filterList = ref<DataGridFilter[]>([]);
  const match = ref<DataGridMatch>("all");
  const sorting = ref<DataGridSort[]>([]);
  const ready = ref(false);

  function apply(view?: Partial<GridView>) {
    const base = defaults();
    grouping.value = view?.grouping ?? [...base.grouping];
    columnOrder.value = view?.columnOrder ?? [...base.columnOrder];
    columnVisibility.value = view?.columnVisibility ?? { ...base.columnVisibility };
    pinned.value = view?.pinned ?? [...base.pinned];
    filterList.value = view?.filters ?? [...(base.filters ?? [])];
    match.value = view?.match ?? base.match ?? "all";
    sorting.value = view?.sorting ?? [...(base.sorting ?? [])];
  }

  apply();
  onMounted(() => {
    apply(readGridView(storageKey()));
    ready.value = true;
  });
  watch(storageKey, key => {
    if (ready.value) apply(readGridView(key));
  });
  watch([grouping, columnOrder, columnVisibility, pinned, filterList, match, sorting], () => {
    if (!ready.value) return;
    writeGridView(storageKey(), {
      grouping: grouping.value,
      columnOrder: columnOrder.value,
      columnVisibility: columnVisibility.value,
      pinned: pinned.value,
      filters: filterList.value,
      match: match.value,
      sorting: sorting.value,
    });
  }, { deep: true });

  function reset() {
    apply();
  }
  /** Whether the layout differs from the one `reset` returns to. */
  const changed = computed(() => {
    const base = defaults();
    const of = (view: GridView) => JSON.stringify([view.grouping, view.columnOrder, Object.entries(view.columnVisibility).sort(), view.pinned, view.sorting ?? []]);
    return of({ grouping: grouping.value, columnOrder: columnOrder.value, columnVisibility: columnVisibility.value, pinned: pinned.value, sorting: sorting.value }) !== of(base);
  });

  return {
    grouping: grouping as Ref<string[]>,
    columnOrder: columnOrder as Ref<string[]>,
    columnVisibility: columnVisibility as Ref<Record<string, boolean>>,
    pinned: pinned as Ref<string[]>,
    filters: filterList as Ref<DataGridFilter[]>,
    match: match as Ref<DataGridMatch>,
    sorting: sorting as Ref<DataGridSort[]>,
    reset,
    changed,
  };
}
