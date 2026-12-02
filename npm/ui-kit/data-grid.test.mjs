import assert from "node:assert/strict";
import { createRequire } from "node:module";
import test from "node:test";
import { pathToFileURL } from "node:url";
import { constructTable, createSortedRowModel, rowSortingFeature, sortFn_alphanumeric, tableFeatures } from "@tanstack/vue-table";
import { gridSort } from "./src/data-grid.ts";

const require = createRequire(import.meta.resolve("@tanstack/vue-table"));
const { storeReactivityBindings } = await import(pathToFileURL(require.resolve("@tanstack/table-core/store-reactivity-bindings")).href);
const features = tableFeatures({
  coreReactivityFeature: storeReactivityBindings(),
  rowSortingFeature,
  sortedRowModel: createSortedRowModel(),
  sortFns: { alphanumeric: sortFn_alphanumeric },
});

function order(rows, column, desc) {
  const sort = gridSort(column);
  const table = constructTable({
    features,
    data: rows,
    columns: [{
      id: column.id,
      header: column.header,
      accessorFn: sort.accessorFn,
      sortUndefined: sort.sortUndefined,
      sortFn: sort.sortFn,
    }],
    getRowId: row => row.id,
    state: { sorting: [{ id: column.id, desc }] },
  });
  return table.getRowModel().rows.map(row => row.id);
}

test("missing dates stay last when the column sorts in either direction", () => {
  const rows = [
    { id: "dated", when: "Nov 27, 2026", stamp: Date.parse("2026-11-27T00:00:00Z") },
    { id: "missing", when: "Date unavailable", stamp: undefined },
    { id: "blank", when: "Date unavailable", stamp: null },
    { id: "older", when: "Nov 1, 2026", stamp: Date.parse("2026-11-01T00:00:00Z") },
  ];
  const column = { id: "when", header: "When", value: row => row.when, sortValue: row => row.stamp };
  assert.deepEqual(order(rows, column, true), ["dated", "older", "missing", "blank"]);
  assert.deepEqual(order(rows, column, false), ["older", "dated", "missing", "blank"]);
});

test("missing levels stay last when the column sorts in either direction", () => {
  const rows = [
    { id: "gold", level: "gold", rank: 3 },
    { id: "missing", level: "", rank: undefined },
    { id: "none", level: "none", rank: 0 },
  ];
  const column = { id: "worst", header: "Weakest level", value: row => row.level, sortValue: row => row.rank };
  assert.deepEqual(order(rows, column, true), ["gold", "none", "missing"]);
  assert.deepEqual(order(rows, column, false), ["none", "gold", "missing"]);
});
