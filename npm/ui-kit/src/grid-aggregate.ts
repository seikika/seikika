import type { DataGridColumn } from "./data-grid";

/**
 * What a group row shows in a column it does not group by: a summary of the leaf values under it,
 * so a collapsed group still says something about each column.
 *
 * - `number`: numeric values, summed and averaged.
 * - `distribution`: few distinct values (levels, booleans, statuses, short enums), with their counts.
 * - `distinct`: many distinct values, counted, with the most common few.
 * - `empty`: no leaf has a value.
 */
export type GridSummary =
  | { kind: "number"; total: number; empty: number; count: number; sum: number; avg: number; min: number; max: number }
  | { kind: "distribution"; total: number; empty: number; buckets: GridBucket[] }
  | { kind: "distinct"; total: number; empty: number; distinct: number; common: GridBucket[] }
  | { kind: "empty"; total: number };

/** One value in a distribution, with how many leaves hold it. */
export interface GridBucket {
  /** The value as the cell displays it. */
  value: string;
  /** Leaves holding it. */
  count: number;
  /** Level name or status key that colours the segment, when the column has one. */
  tone?: string;
}

/** Most distinct values a column can have and still be drawn as a distribution. */
export const MAX_CATEGORIES = 6;
/** Common values a `distinct` summary keeps for its detail. */
const COMMON = 3;

function blank(value: unknown) {
  return value === undefined || value === null || value === "" || (Array.isArray(value) && value.length === 0);
}

function label(value: unknown) {
  if (Array.isArray(value)) return value.map(String).join(", ");
  if (value === true) return "yes";
  if (value === false) return "no";
  return String(value);
}

function numeric<T>(column: DataGridColumn<T>, raws: unknown[]) {
  if (column.type === "number") return true;
  if (column.type && column.type !== "text") return false;
  if (column.presentation === "level" || column.presentation === "status") return false;
  const present = raws.filter(raw => !blank(raw));
  return present.length > 0 && present.every(raw => typeof raw === "number" && Number.isFinite(raw));
}

/**
 * Summarise one column over the leaf rows of a group. Columns with their own `aggregate` (a count or
 * a series) are left to it and return undefined.
 */
export function summarize<T>(column: DataGridColumn<T>, rows: readonly T[], maxCategories = MAX_CATEGORIES): GridSummary | undefined {
  if (column.aggregate) return undefined;
  const total = rows.length;
  const raws = rows.map(row => column.filterValue ? column.filterValue(row) : column.value(row));
  if (numeric(column, raws)) {
    // One pass, without spreading the group into Math.min: a large group exceeds argument limits.
    let count = 0, sum = 0, min = Infinity, max = -Infinity;
    for (const raw of raws) {
      if (blank(raw)) continue;
      const n = typeof raw === "number" ? raw : Number(raw);
      if (!Number.isFinite(n)) continue;
      count++;
      sum += n;
      if (n < min) min = n;
      if (n > max) max = n;
    }
    if (!count) return { kind: "empty", total };
    return { kind: "number", total, empty: total - count, count, sum, avg: sum / count, min, max };
  }
  const counts = new Map<string, GridBucket>();
  let empty = 0;
  rows.forEach((row, index) => {
    const raw = raws[index];
    const shown = column.value(row);
    if (blank(raw) || blank(shown)) { empty++; return; }
    const value = label(shown);
    const bucket = counts.get(value);
    if (bucket) bucket.count++;
    else {
      const tone = column.presentation === "level" ? value.toLowerCase() : column.presentation === "status" ? column.status?.(row) : undefined;
      counts.set(value, tone ? { value, count: 1, tone } : { value, count: 1 });
    }
  });
  if (!counts.size) return { kind: "empty", total };
  const byCount = [...counts.values()].sort((a, b) => b.count - a.count || a.value.localeCompare(b.value));
  const enumerated = column.type === "level" || column.type === "boolean" || column.presentation === "level" || column.presentation === "status";
  if (!enumerated && counts.size > maxCategories) {
    return { kind: "distinct", total, empty, distinct: counts.size, common: byCount.slice(0, COMMON) };
  }
  let buckets = byCount;
  if (column.levels?.length) {
    const order = column.levels.map(level => level.toLowerCase());
    const rank = (b: GridBucket) => { const at = order.indexOf(b.value.toLowerCase()); return at < 0 ? order.length : at; };
    buckets = byCount.slice().sort((a, b) => rank(a) - rank(b) || b.count - a.count);
  } else if (column.type === "boolean") {
    const rank = (b: GridBucket) => (b.value === "yes" ? 0 : b.value === "no" ? 1 : 2);
    buckets = byCount.slice().sort((a, b) => rank(a) - rank(b));
  }
  return { kind: "distribution", total, empty, buckets };
}

/** A number as a short cell label: whole numbers grouped, fractions to one decimal place. */
export function formatNumber(n: number) {
  return n.toLocaleString("en-US", { maximumFractionDigits: Number.isInteger(n) ? 0 : 1 });
}

/** The words the cell shows: a short headline and a quieter second line. */
export function summaryText(summary: GridSummary): { main: string; sub?: string } {
  switch (summary.kind) {
    case "number":
      return {
        main: "avg " + formatNumber(summary.avg),
        sub: "Σ " + formatNumber(summary.sum) + (summary.empty ? " · " + formatNumber(summary.empty) + " empty" : ""),
      };
    case "distribution": {
      const [first, second] = summary.buckets;
      const more = summary.buckets.length - 2;
      const parts = [first, second].filter(Boolean).map(b => b.value + " " + formatNumber(b.count));
      return {
        main: parts.join(" · ") + (more > 0 ? " · +" + more : ""),
        sub: summary.empty ? formatNumber(summary.empty) + " empty" : undefined,
      };
    }
    case "distinct":
      return {
        main: formatNumber(summary.distinct) + " distinct",
        sub: summary.empty ? formatNumber(summary.empty) + " empty" : undefined,
      };
    case "empty":
      return { main: "all empty" };
  }
}

/** The full summary as one sentence, for the tooltip and screen readers. */
export function summaryDetail(summary: GridSummary, header: string): string {
  const of = (n: number) => formatNumber(n) + " of " + formatNumber(summary.total);
  switch (summary.kind) {
    case "number":
      return `${header}: average ${formatNumber(summary.avg)}, sum ${formatNumber(summary.sum)}, min ${formatNumber(summary.min)}, max ${formatNumber(summary.max)} over ${of(summary.count)}` +
        (summary.empty ? `; ${formatNumber(summary.empty)} empty` : "");
    case "distribution":
      return `${header}: ` + summary.buckets.map(b => `${b.value} ${of(b.count)}`).join(", ") +
        (summary.empty ? `, empty ${of(summary.empty)}` : "");
    case "distinct":
      return `${header}: ${formatNumber(summary.distinct)} distinct values in ${formatNumber(summary.total - summary.empty)}` +
        (summary.empty ? `, ${formatNumber(summary.empty)} empty` : "") +
        "; most common " + summary.common.map(b => `${b.value} (${formatNumber(b.count)})`).join(", ");
    case "empty":
      return `${header}: empty in all ${formatNumber(summary.total)}`;
  }
}
