import { hrefTo } from "./nav";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import type { CatalogReport } from "../types";
import { catalogEntityPath } from "./routes";
import { dimensions, groupKey, groupValue, type ExplorerEntry } from "./explore";

/** One catalog entity prepared for the data grid. */
export interface CatalogGridRow {
  /** Canonical entity id. */
  id: string;
  /** Display name. */
  name: string;
  /** In-page destination for the entity. */
  href: string;
  /** Kind and publisher, shown under the name. */
  context: string;
  /** Display text keyed by grouping dimension. */
  text: Record<string, string>;
  /** Stable grouping keys, independent of display text. */
  key: Record<string, string>;
  /** Seven UTC-day assessment counts, when this entity has one. */
  series?: number[];
}

/** Leaf identity used by the grid's row model. */
export function catalogRowKey(row: CatalogGridRow) {
  return row.id;
}

/** Columns for the current catalog, including properties that start hidden. */
export function catalogColumns(entries: ExplorerEntry[], seriesLabel?: string): DataGridColumn<CatalogGridRow>[] {
  const columns: DataGridColumn<CatalogGridRow>[] = [
    {
      id: "name", header: "Name", group: "Identity", size: 240, groupable: false,
      value: row => row.name, href: row => row.href, context: row => row.context,
    },
  ];
  for (const [id, header] of dimensions(entries)) {
    const identity = id === "kind" || id === "source" || id === "owner";
    columns.push({
      id, header, group: id.startsWith("relation:") ? "Relationships" : identity ? "Identity" : "Properties",
      value: row => row.text[id] ?? "Unassigned",
      groupKey: row => row.key[id] ?? "",
      visible: identity,
    });
  }
  columns.push({
    id: "entities", header: "Entities", group: "Activity", aggregate: "count", groupable: false, size: 110,
    value: () => 1,
  });
  if (seriesLabel) columns.push({
    id: "series", header: "Assessments", group: "Activity", aggregate: "sum-series", groupable: false,
    seriesLabel, size: 150, value: row => row.series,
  });
  return columns;
}

/** Flat entity rows. The grid derives group headers from the reader's grouping. */
export function catalogRows(data: CatalogReport, entries: ExplorerEntry[], bins: Map<string, number>) {
  const fields = dimensions(entries).map(([id]) => id);
  return entries.map(entry => {
    const text: Record<string, string> = {};
    const key: Record<string, string> = {};
    for (const id of fields) {
      text[id] = groupValue(data, entry, id);
      key[id] = groupKey(data, entry, id);
    }
    const bin = bins.get(entry.id);
    const series = bin === undefined ? undefined : Array.from({ length: 7 }, (_, index) => Number(index === bin));
    return {
      id: entry.id, name: entry.label, href: hrefTo(catalogEntityPath(data, entry.id)),
      context: entry.kind + " · " + (data.sources?.[entry.source]?.title ?? data.portal),
      text, key, series,
    };
  });
}
