import assert from "node:assert/strict";
import test from "node:test";
import { nextTick, ref } from "vue";
import { commitCascadeFilter, describeFilter, inferFieldType, operatorsFor, parseOperand, passesFilter } from "../src/lib/cascade-filter.ts";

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

test("an operator path commits is-not, and an operand operator asks for a value instead of adding", async () => {
  let filters = [];
  const asked = [];
  const set = next => { filters = next; };
  commitCascadeFilter(filters, [["owner", "ne", "ada"]], resolve, set, () => {}, run => run());
  assert.deepEqual(filters, [{ field: "owner", key: "ada", value: "Ada", op: "ne" }]);
  commitCascadeFilter(filters, [["owner", "eq", "team"]], resolve, set, () => {}, run => run());
  assert.equal(filters.length, 1, "one filter per property");
  commitCascadeFilter(filters, [["size", "gt"]], resolve, set, () => {}, run => run(), (field, op) => asked.push([field, op]));
  assert.deepEqual(asked, [["size", "gt"]]);
  assert.equal(filters.length, 1, "nothing is added until the operand is entered");
  commitCascadeFilter(filters, [["kind", "eq", "team"]], resolve, set, () => {}, run => run());
  assert.deepEqual(filters.at(-1), { field: "kind", key: "team", value: "Team" }, "is stays the plain shape saved views already use");
});

test("field types pick their operators", () => {
  assert.equal(inferFieldType([3, 4.5, null]), "number");
  assert.equal(inferFieldType(["2026-11-21", "2026-11-23T10:00:00Z"]), "date");
  assert.equal(inferFieldType([true, false]), "boolean");
  assert.equal(inferFieldType(["critical", 3]), "text");
  assert.equal(inferFieldType([]), "text");
  assert.deepEqual(operatorsFor("number"), ["eq", "ne", "gt", "lt"]);
  assert.deepEqual(operatorsFor("date"), ["eq", "ne", "before", "after"]);
  assert.deepEqual(operatorsFor("text"), ["eq", "ne", "contains"]);
});

test("operators compare the raw value and reject unusable operands", () => {
  assert.equal(passesFilter({ field: "f", value: "crit", op: "contains" }, "k", "Critical", "Critical"), true);
  assert.equal(passesFilter({ field: "f", value: "low", op: "contains" }, "k", "Critical", "Critical"), false);
  assert.equal(passesFilter({ field: "f", value: "10", op: "gt" }, "12", "12", 12), true);
  assert.equal(passesFilter({ field: "f", value: "10", op: "lt" }, "12", "12", 12), false);
  assert.equal(passesFilter({ field: "f", value: "10", op: "gt" }, "Unassigned", "Unassigned", undefined), false, "a missing value never passes a comparison");
  assert.equal(passesFilter({ field: "f", value: "2026-11-22", op: "after" }, "x", "x", "2026-11-23"), true);
  assert.equal(passesFilter({ field: "f", value: "2026-11-22", op: "before" }, "x", "x", "2026-11-23"), false);
  assert.equal(passesFilter({ field: "f", key: "a", value: "A", op: "ne" }, "b", "B", "B"), true);
  assert.equal(passesFilter({ field: "f", key: "a", value: "A" }, "a", "A", "A"), true);
  assert.deepEqual(parseOperand("number", "gt", " 2.5 "), { ok: true, value: "2.5" });
  assert.equal(parseOperand("number", "gt", "ten").ok, false);
  assert.equal(parseOperand("date", "after", "21/11/2026").ok, false);
  assert.equal(parseOperand("text", "contains", "  ").ok, false);
  assert.equal(describeFilter({ field: "f", value: "10", op: "gt" }, "size"), "size > 10");
  assert.equal(describeFilter({ field: "f", value: "Ada" }, "assessor"), "assessor is Ada");
});

test("review fixes: number operands, missing values in contains, unknown operators and offsetless datetimes", () => {
  // A number input bound with v-model can hand over a number, not a string.
  assert.deepEqual(parseOperand("number", "gt", 10), { ok: true, value: "10" });
  assert.equal(parseOperand("number", "gt", undefined).ok, false);
  // An entity with no value is not "Unassigned" text for contains.
  assert.equal(passesFilter({ field: "owner", value: "sign", op: "contains" }, "", "Unassigned", null), false);
  assert.equal(passesFilter({ field: "owner", value: "ad", op: "contains" }, "ada", "Ada Lovelace", "ada"), true, "contains reads the raw value");
  assert.equal(passesFilter({ field: "kind", value: "serv", op: "contains" }, "service", "Service", undefined), true, "dimensions without a raw value read the label");
  // A filter saved by a later version with an unknown operator still describes itself.
  assert.equal(describeFilter({ field: "f", value: "1", op: "between" }, "size"), "size is 1");
  // A datetime without an offset is UTC, the same instant whatever the reader's timezone.
  assert.equal(passesFilter({ field: "f", value: "2026-11-22T10:00:00Z", op: "after" }, "x", "x", "2026-11-22T10:30:00"), true);
  assert.equal(passesFilter({ field: "f", value: "2026-11-22T10:00:00", op: "before" }, "x", "x", "2026-11-22T09:30:00Z"), true);
});
