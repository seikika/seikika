import assert from "node:assert/strict";
import test from "node:test";
import { areas, ceiling, changes, percent, points } from "../../ui/src/history.ts";

const series = [{ key: "none" }, { key: "silver" }];
const day = (n, none, silver) => ({ day: "2026-01-0" + n, inScope: none + silver, levels: { none, silver } });

test("a level that a day does not name counts as nothing", () => {
  const [point] = points([{ day: "2026-01-01", inScope: 3, levels: { silver: 3 } }], series);
  assert.deepEqual(point, { day: "2026-01-01", total: 3, values: [0, 3] });
  assert.deepEqual(points([{ day: "2026-01-01", inScope: 4, meeting: 1 }], [{ key: "meeting" }])[0].values, [1]);
});

test("the table holds the first day and each day that differs, newest first", () => {
  const all = points([day(1, 2, 1), day(2, 2, 1), day(3, 1, 2), day(4, 1, 2)], series);
  assert.deepEqual(changes(all).map(p => p.day), ["2026-01-03", "2026-01-01"]);
});

test("the areas stand on each other and close", () => {
  const all = points([day(1, 2, 1), day(2, 1, 3)], series);
  assert.deepEqual(areas(all, 4), ["M0 2H1V3H2V4H1V4H0Z", "M0 1H1V0H2V3H1V2H0Z"]);
  assert.deepEqual(areas([], 4), []);
});

test("the axis ends at a round number", () => {
  const top = total => ceiling([{ day: "", values: [], total }]);
  assert.deepEqual([0, 1, 7, 40, 41, 130, 999].map(top), [2, 2, 8, 40, 50, 200, 1000]);
  assert.equal(percent(1, 3), 33);
  assert.equal(percent(0, 0), 0);
});
