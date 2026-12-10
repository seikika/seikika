import assert from "node:assert/strict";
import { createRequire } from "node:module";
import test from "node:test";
import { pathToFileURL } from "node:url";
import { constructTable, createSortedRowModel, rowSortingFeature, sortFn_alphanumeric, tableFeatures } from "@tanstack/vue-table";
import { filterChoices, filterRows, gridSort, matchesFilter } from "./src/data-grid.ts";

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

const crates = [
  { id: "api", lines: 11608, level: "none", doc: true, owner: "core" },
  { id: "cli", lines: 40211, level: "bronze", doc: false, owner: "core" },
  { id: "org", lines: 900, level: "gold", doc: true, owner: "" },
];
const columns = [
  { id: "id", header: "Name", value: row => row.id },
  { id: "lines", header: "Code lines", type: "number", value: row => row.lines.toLocaleString("en"), filterValue: row => row.lines },
  { id: "level", header: "Level", type: "level", levels: ["none", "bronze", "silver", "gold"], value: row => row.level },
  { id: "doc", header: "Crate doc", type: "boolean", value: row => row.doc },
  { id: "owner", header: "Owner", value: row => row.owner },
];
const ids = rows => rows.map(row => row.id);

test("number filters compare the raw value, not the formatted text", () => {
  assert.deepEqual(ids(filterRows(crates, columns, [{ column: "lines", op: "gt", value: "10000" }])), ["api", "cli"]);
  assert.deepEqual(ids(filterRows(crates, columns, [{ column: "lines", op: "lte", value: "900" }])), ["org"]);
});

test("level filters follow the level order", () => {
  assert.deepEqual(ids(filterRows(crates, columns, [{ column: "level", op: "at-least", value: "bronze" }])), ["cli", "org"]);
  assert.deepEqual(ids(filterRows(crates, columns, [{ column: "level", op: "below", value: "silver" }])), ["api", "cli"]);
});

test("all needs every condition; any needs one", () => {
  const filters = [{ column: "doc", op: "true" }, { column: "level", op: "is", value: "gold" }];
  assert.deepEqual(ids(filterRows(crates, columns, filters, "all")), ["org"]);
  assert.deepEqual(ids(filterRows(crates, columns, filters, "any")), ["api", "org"]);
});

test("text is case-blind, emptiness is a condition, and a half-built condition hides nothing", () => {
  assert.equal(matchesFilter(columns[0], crates[0], { column: "id", op: "contains", value: "AP" }), true);
  assert.deepEqual(ids(filterRows(crates, columns, [{ column: "owner", op: "empty" }])), ["org"]);
  assert.deepEqual(ids(filterRows(crates, columns, [{ column: "owner", op: "is" }])), ["api", "cli", "org"]);
  assert.deepEqual(ids(filterRows(crates, columns, [{ column: "gone", op: "is", value: "x" }])), ["api", "cli", "org"]);
});

test("pick lists come from the rows, or from the level order, and give up when long", () => {
  assert.deepEqual(filterChoices(crates, columns[4]), ["core"]);
  assert.deepEqual(filterChoices(crates, columns[2]), ["none", "bronze", "silver", "gold"]);
  assert.equal(filterChoices(crates, columns[0], 2), undefined);
  assert.equal(filterChoices(crates, columns[1]), undefined);
});

test("cards beside the grid follow its sort, values first and ties in order", async () => {
  const { sortRows } = await import("./src/data-grid.ts");
  const rows = [{ n: "Go", s: 4 }, { n: "JSON", s: undefined }, { n: "Rust", s: 70 }, { n: "Shell", s: 4 }];
  const columns = [{ id: "name", header: "Name", value: r => r.n }, { id: "f:share", header: "Share", value: r => String(r.s), sortValue: r => r.s }];
  assert.deepEqual(sortRows(rows, columns, [{ id: "f:share", desc: true }]).map(r => r.n), ["Rust", "Go", "Shell", "JSON"]);
  assert.deepEqual(sortRows(rows, columns, [{ id: "f:share" }]).map(r => r.n), ["Go", "Shell", "Rust", "JSON"]);
  assert.deepEqual(sortRows(rows, columns, [{ id: "name", desc: true }]).map(r => r.n), ["Shell", "Rust", "JSON", "Go"]);
  // An unknown column leaves the order as it was.
  assert.deepEqual(sortRows(rows, columns, [{ id: "gone" }]), rows);
});
