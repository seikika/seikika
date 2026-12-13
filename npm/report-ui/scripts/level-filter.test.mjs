import assert from "node:assert/strict";
import test from "node:test";
import { filterRows } from "../../ui-kit/src/data-grid.ts";
import { EVIDENCE, evidenceOf, evidenceState, segmentEvidence, LOWEST, levelCondition, levelOf, levelPath, queryWithLevel, withLevel } from "../src/lib/level-filter.ts";

const column = { id: LOWEST, header: "Lowest level", type: "level", levels: ["none", "bronze", "silver", "gold"], value: row => row.lowest };
const rows = [{ id: "a", lowest: "gold" }, { id: "b", lowest: "bronze" }, { id: "c", lowest: undefined }, { id: "d", lowest: "gold" }];

test("a level in the address becomes one condition on the Lowest level column", () => {
  assert.deepEqual(levelCondition("gold"), { column: LOWEST, op: "is", value: "gold" });
  assert.deepEqual(levelCondition("unscored"), { column: LOWEST, op: "empty" });
  const others = [{ column: "f:path", op: "contains", value: "docs" }];
  // It replaces an earlier level and keeps the reader's other conditions.
  assert.deepEqual(withLevel([...others, levelCondition("none")], "gold"), [...others, { column: LOWEST, op: "is", value: "gold" }]);
  // An unknown level adds nothing and clears the old one.
  assert.deepEqual(withLevel([...others, levelCondition("none")], "platinum"), others);
});

test("the condition keeps the entities the bar counts at that level, in grid and cards alike", () => {
  assert.deepEqual(filterRows(rows, [column], withLevel([], "gold")).map(r => r.id), ["a", "d"]);
  assert.deepEqual(filterRows(rows, [column], withLevel([], "bronze")).map(r => r.id), ["b"]);
  assert.deepEqual(filterRows(rows, [column], withLevel([], "unscored")).map(r => r.id), ["c"]);
});

test("the address names a level only while one condition picks it", () => {
  assert.equal(levelOf([]), undefined);
  assert.equal(levelOf(withLevel([], "silver")), "silver");
  assert.equal(levelOf(withLevel([], "unscored")), "unscored");
  // A reader who changes the comparison, or adds a second level condition, leaves the address without one.
  assert.equal(levelOf([{ column: LOWEST, op: "at-least", value: "silver" }]), undefined);
  assert.equal(levelOf([levelCondition("gold"), levelCondition("none")]), undefined);
});

test("bar links open the kind's list at the level, keeping its query", () => {
  assert.equal(levelPath("catalog/Doc", "gold"), "catalog/Doc?level=gold");
  assert.equal(levelPath("catalog/Doc?role=meta", "none"), "catalog/Doc?role=meta&level=none");
  // A kind with a list of its own has no level filter to land on.
  assert.equal(levelPath("tracks?role=meta", "gold"), "tracks?role=meta");
  assert.equal(levelPath("catalog/Doc", "platinum"), "catalog/Doc");
  assert.equal(queryWithLevel({ view: "cards", q: "x" }, "gold"), "view=cards&q=x&level=gold");
  assert.equal(queryWithLevel({ view: "cards", level: "gold" }, undefined), "view=cards");
});

test("a split bar keeps the exact evidence cohort, a whole-level link clears it", () => {
  const parts = [{ level: "bronze" }, { level: "bronze", hollow: true }, { level: "gold", unrun: true }];
  const selected = segmentEvidence(parts, parts[1]);
  const filters = withLevel([], "bronze", selected);
  const items = ["", "hollow", "unrun"].map((status, i) => ({ ...rows[1], id: String(i), status }));
  const evidence = { id: EVIDENCE, header: "Evidence", value: row => evidenceState(row.status) };
  assert.deepEqual(filterRows(items, [column, evidence], filters).map(r => r.id), ["1"]);
  assert.equal(evidenceOf(filters), "Not assessed");
  assert.equal(levelPath("catalog/Crate", "bronze", selected), "catalog/Crate?level=bronze&evidence=Not+assessed");
  assert.equal(queryWithLevel({ level: "bronze", evidence: selected, q: "a" }, undefined), "q=a");
  assert.equal(segmentEvidence(parts, parts[2]), undefined);
  assert.equal(segmentEvidence(parts), undefined);
  assert.deepEqual(withLevel(filters, "bronze"), [levelCondition("bronze")]);
  assert.deepEqual(withLevel(filters, ""), []);
});
