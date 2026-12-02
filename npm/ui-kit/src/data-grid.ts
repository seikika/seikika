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
