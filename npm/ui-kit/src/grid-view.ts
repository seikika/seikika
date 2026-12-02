import { onMounted, ref, watch, type Ref } from "vue";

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
  const ready = ref(false);

  function apply(view?: Partial<GridView>) {
    const base = defaults();
    grouping.value = view?.grouping ?? [...base.grouping];
    columnOrder.value = view?.columnOrder ?? [...base.columnOrder];
    columnVisibility.value = view?.columnVisibility ?? { ...base.columnVisibility };
    pinned.value = view?.pinned ?? [...base.pinned];
  }

  apply();
  onMounted(() => {
    apply(readGridView(storageKey()));
    ready.value = true;
  });
  watch(storageKey, key => {
    if (ready.value) apply(readGridView(key));
  });
  watch([grouping, columnOrder, columnVisibility, pinned], () => {
    if (!ready.value) return;
    writeGridView(storageKey(), {
      grouping: grouping.value,
      columnOrder: columnOrder.value,
      columnVisibility: columnVisibility.value,
      pinned: pinned.value,
    });
  });

  function reset() {
    apply();
  }

  return {
    grouping: grouping as Ref<string[]>,
    columnOrder: columnOrder as Ref<string[]>,
    columnVisibility: columnVisibility as Ref<Record<string, boolean>>,
    pinned: pinned as Ref<string[]>,
    reset,
  };
}
