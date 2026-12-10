/** How a group row combines the leaf values in one column. */
export type DataGridAggregate = "count" | "sum-series";

/** How a leaf cell is drawn. `text` is the default. */
export type DataGridPresentation = "text" | "level" | "status";

/** One column in the initial sort. Later header clicks replace it. */
export interface DataGridSort {
  /** Column id. */
  id: string;
  /** Descending order. */
  desc?: boolean;
}

/**
 * One leaf column in a data grid.
 *
 * `groupKey` separates rows when the visible value is not a stable identity,
 * such as two sources that share a title. Header bands come from `group`:
 * contiguous columns with the same band form one column group.
 */
export interface DataGridColumn<T> {
  /** Stable id used for grouping, order, visibility, and saved views. */
  id: string;
  /** Header text. */
  header: string;
  /** Header-band label. Contiguous columns with the same label form one group. */
  group?: string;
  /** Value displayed for a leaf row. */
  value: (row: T) => unknown;
  /** Stable grouping key when it differs from `value`. */
  groupKey?: (row: T) => string;
  /** Group-row label. Defaults to the leaf value of the first row in the group. */
  groupLabel?: (key: unknown, rows: T[]) => string;
  /** Destination for a leaf link. Omit it to render text. */
  href?: (row: T) => string | undefined;
  /** Secondary line under a leaf cell. */
  context?: (row: T) => string | undefined;
  /** Group-row reduction. Omit it for a label column. */
  aggregate?: DataGridAggregate;
  /**
   * Comparison key when the displayed value would sort in the wrong order,
   * such as a formatted date or a level name. Missing keys sort last.
   */
  sortValue?: (row: T) => string | number | undefined;
  /** First header click sorts descending. Use it for dates. */
  sortDescFirst?: boolean;
  /** Cell drawing. `level` uses the score badge. `status` uses a tinted word. */
  presentation?: DataGridPresentation;
  /** Status key for a `status` cell, such as `pass`, `fail`, or `recorded`. */
  status?: (row: T) => string | undefined;
  /** Machine-readable instant for a `<time>` element. The cell still shows `value`. */
  time?: (row: T) => string | undefined;
  /** When false, the column starts hidden and can be added from the column menu. */
  visible?: boolean;
  /** When false, readers cannot group by this column. */
  groupable?: boolean;
  /** Initial width in pixels. */
  size?: number;
  /** Text before the comma-separated counts of a `sum-series` cell. */
  seriesLabel?: string;
  /**
   * Catalog value drawn with redaction and entity links. `value` stays the
   * text used for sorting and grouping.
   */
  catalog?: (row: T) => unknown;
  /** Builds a URL for an entity reference inside `catalog`. */
  catalogHref?: (id: string) => string;
  /** What the column holds, for the filter's comparisons. Defaults to `text`. */
  type?: DataGridType;
  /** Level names from lowest to highest, for a `level` column's "at least" and "below". */
  levels?: string[];
  /** Value the filter compares when it differs from `value`, such as a raw number behind formatted text. */
  filterValue?: (row: T) => unknown;
  /** When false, the column is left out of the filter builder. */
  filterable?: boolean;
}

/**
 * Sort options for one column.
 *
 * A missing `sortValue` stays at the end in both directions. The accessor is
 * undefined for that row so the table's `sortUndefined: "last"` applies before
 * a descending sort flips the comparison.
 */
export function gridSort<T>(column: DataGridColumn<T>) {
  const key = column.sortValue;
  if (!key) {
    return {
      accessorFn: (row: T) => column.value(row),
      sortUndefined: false as const,
      sortFn: "alphanumeric" as const,
    };
  }
  return {
    accessorFn: (row: T) => {
      const value = key(row);
      return value === undefined || value === null ? undefined : value;
    },
    sortUndefined: "last" as const,
    sortFn: (rowA: { original: unknown }, rowB: { original: unknown }) => {
      const left = key(rowA.original as T);
      const right = key(rowB.original as T);
      if (left === undefined || left === null || right === undefined || right === null || left === right) return 0;
      return left < right ? -1 : 1;
    },
  };
}

/** What a column holds, which decides the filter operators readers are offered. `text` is the default. */
export type DataGridType = "text" | "number" | "boolean" | "level";

/** A comparison in one filter condition. */
export type DataGridFilterOp =
  | "contains" | "not-contains" | "is" | "is-not" | "empty" | "not-empty"
  | "eq" | "ne" | "gt" | "gte" | "lt" | "lte"
  | "true" | "false"
  | "at-least" | "below";

/** One condition in the grid's filter: a column, a comparison and, for most comparisons, a value. */
export interface DataGridFilter {
  /** Column id. */
  column: string;
  /** Comparison. */
  op: DataGridFilterOp;
  /** The value compared against, as typed or picked. Unused by `empty`, `not-empty`, `true` and `false`. */
  value?: string;
}

/** Whether a row must match every condition or any of them. */
export type DataGridMatch = "all" | "any";

const OPS: Record<DataGridType, { op: DataGridFilterOp; label: string }[]> = {
  text: [
    { op: "contains", label: "contains" }, { op: "not-contains", label: "does not contain" },
    { op: "is", label: "is" }, { op: "is-not", label: "is not" },
    { op: "empty", label: "is empty" }, { op: "not-empty", label: "is not empty" },
  ],
  number: [
    { op: "eq", label: "=" }, { op: "ne", label: "≠" }, { op: "gt", label: ">" }, { op: "gte", label: "≥" },
    { op: "lt", label: "<" }, { op: "lte", label: "≤" },
    { op: "empty", label: "is empty" }, { op: "not-empty", label: "is not empty" },
  ],
  boolean: [{ op: "true", label: "is yes" }, { op: "false", label: "is no" }, { op: "empty", label: "is empty" }],
  level: [
    { op: "is", label: "is" }, { op: "is-not", label: "is not" },
    { op: "at-least", label: "is at least" }, { op: "below", label: "is below" },
    { op: "empty", label: "is empty" },
  ],
};

/** The comparisons offered for a column type, first one the default, with the words the builder shows. */
export function filterOps(type: DataGridType = "text") {
  return OPS[type];
}

/** Whether a comparison needs a value. */
export function filterNeedsValue(op: DataGridFilterOp) {
  return !["empty", "not-empty", "true", "false"].includes(op);
}

function blank(value: unknown) {
  return value === undefined || value === null || value === "" || (Array.isArray(value) && value.length === 0);
}

/**
 * Whether one row meets one condition. Text compares without regard to case. A condition still
 * missing its value matches every row, so a half-built filter hides nothing.
 */
export function matchesFilter<T>(column: DataGridColumn<T>, row: T, filter: DataGridFilter): boolean {
  const raw = column.filterValue ? column.filterValue(row) : column.value(row);
  const { op } = filter;
  if (op === "empty") return blank(raw);
  if (op === "not-empty") return !blank(raw);
  if (op === "true") return raw === true || raw === "true" || raw === "yes" || raw === "Yes";
  if (op === "false") return raw === false || raw === "false" || raw === "no" || raw === "No";
  const wanted = (filter.value ?? "").trim();
  if (!wanted) return true;
  const type = column.type ?? "text";
  if (type === "number") {
    const n = typeof raw === "number" ? raw : Number(raw);
    const w = Number(wanted);
    if (blank(raw) || Number.isNaN(n) || Number.isNaN(w)) return op === "ne";
    return op === "eq" ? n === w : op === "ne" ? n !== w : op === "gt" ? n > w : op === "gte" ? n >= w : op === "lt" ? n < w : op === "lte" ? n <= w : true;
  }
  const text = blank(raw) ? "" : String(raw).toLowerCase();
  const w = wanted.toLowerCase();
  if (type === "level" && (op === "at-least" || op === "below")) {
    const order = (column.levels ?? []).map(level => level.toLowerCase());
    const at = order.indexOf(text);
    const target = order.indexOf(w);
    if (at < 0 || target < 0) return false;
    return op === "at-least" ? at >= target : at < target;
  }
  if (op === "contains") return text.includes(w);
  if (op === "not-contains") return !text.includes(w);
  if (op === "is") return text === w;
  if (op === "is-not") return text !== w;
  return true;
}

/**
 * The rows in the grid's sort order, for views beside the grid, such as cards, that follow it. Each
 * sort applies in turn; a row with no value for a column stays last in both directions, as in the grid,
 * and rows that tie keep their order.
 */
export function sortRows<T>(rows: readonly T[], columns: readonly DataGridColumn<T>[], sorting: readonly DataGridSort[]): T[] {
  const keys = sorting.flatMap(sort => {
    const column = columns.find(c => c.id === sort.id);
    return column ? [{ value: column.sortValue ?? column.value, desc: sort.desc }] : [];
  });
  if (!keys.length) return [...rows];
  return rows.map((row, index) => ({ row, index })).sort((a, b) => {
    for (const key of keys) {
      const x = key.value(a.row);
      const y = key.value(b.row);
      const missingX = x === undefined || x === null || x === "";
      const missingY = y === undefined || y === null || y === "";
      if (missingX || missingY) {
        if (missingX !== missingY) return missingX ? 1 : -1;
        continue;
      }
      const order = typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y), undefined, { numeric: true });
      if (order) return key.desc ? -order : order;
    }
    return a.index - b.index;
  }).map(entry => entry.row);
}

/** The rows that meet the filter. No conditions keeps every row. */
export function filterRows<T>(rows: readonly T[], columns: readonly DataGridColumn<T>[], filters: readonly DataGridFilter[], match: DataGridMatch = "all"): T[] {
  const byId = new Map(columns.map(column => [column.id, column]));
  const active = filters.filter(filter => byId.has(filter.column));
  if (!active.length) return rows.slice();
  return rows.filter(row => {
    const test = (filter: DataGridFilter) => matchesFilter(byId.get(filter.column)!, row, filter);
    return match === "any" ? active.some(test) : active.every(test);
  });
}

/** Distinct display values of a column, for a pick list. Undefined when there are too many to pick from. */
export function filterChoices<T>(rows: readonly T[], column: DataGridColumn<T>, limit = 40): string[] | undefined {
  if (column.type === "level" && column.levels?.length) return column.levels.slice();
  if (column.type === "number" || column.type === "boolean") return undefined;
  const seen = new Set<string>();
  for (const row of rows) {
    const raw = column.filterValue ? column.filterValue(row) : column.value(row);
    if (blank(raw)) continue;
    seen.add(String(raw));
    if (seen.size > limit) return undefined;
  }
  return [...seen].sort((a, b) => a.localeCompare(b));
}
