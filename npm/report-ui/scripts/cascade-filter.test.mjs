import assert from "node:assert/strict";
import test from "node:test";
import { nextTick, ref } from "vue";
import { commitCascadeFilter } from "../src/lib/cascade-filter.ts";

const labels = { ada: "Ada", team: "Team" };

function resolve(field, key) {
  const label = labels[key];
  return field && label ? { label } : undefined;
}

test("the filter is appended, the path is shown, and the next tick clears only the path", async () => {
  const filters = ref([]);
  const selection = ref([]);
  const calls = [];
  function setFilters(next) {
    calls.push("filters");
    filters.value = next;
  }
  function setSelection(next) {
    calls.push(next.length ? "selection" : "clear");
    selection.value = next;
  }
  commitCascadeFilter([], [["owner", "ada"]], resolve, setFilters, setSelection, nextTick);
  assert.deepEqual(calls, ["filters", "selection"]);
  assert.deepEqual(filters.value, [{ field: "owner", key: "ada", value: "Ada" }]);
  assert.deepEqual(selection.value, [["owner", "ada"]]);

  commitCascadeFilter(filters.value, [["kind", "team"]], resolve, setFilters, setSelection, nextTick);
  assert.deepEqual(filters.value.map(filter => filter.field), ["owner", "kind"]);
  assert.deepEqual(selection.value, [["kind", "team"]]);

  await nextTick();
  assert.deepEqual(selection.value, []);
  assert.deepEqual(filters.value.map(filter => filter.field), ["owner", "kind"]);
});

test("a path that is not a property and a value does not change the filters", () => {
  const filters = [{ field: "owner", key: "ada", value: "Ada" }];
  let filtersSet = false;
  let selectionSet = false;
  const ignore = () => { filtersSet = true; };
  const ignoreSelection = () => { selectionSet = true; };
  commitCascadeFilter(filters, [], resolve, ignore, ignoreSelection, () => {});
  commitCascadeFilter(filters, [["owner"]], resolve, ignore, ignoreSelection, () => {});
  commitCascadeFilter(filters, [[undefined, "ada"]], resolve, ignore, ignoreSelection, () => {});
  commitCascadeFilter(filters, [["owner", "missing"]], resolve, ignore, ignoreSelection, () => {});
  commitCascadeFilter(filters, [["owner", "team"]], resolve, ignore, ignoreSelection, () => {});
  assert.equal(filtersSet, false);
  assert.equal(selectionSet, false);
});
