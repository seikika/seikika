import assert from "node:assert/strict";
import test from "node:test";
import { summarize, summaryDetail, summaryText } from "./src/grid-aggregate.ts";

const rows = [
  { n: 4, level: "bronze", ok: true, name: "a", status: "pass" },
  { n: 6, level: "gold", ok: false, name: "b", status: "fail" },
  { n: null, level: "bronze", ok: true, name: "", status: "pass" },
  { n: 2, level: undefined, ok: undefined, name: "c", status: "pass" },
];

test("numbers are averaged and summed, and empties counted apart", () => {
  const s = summarize({ id: "n", header: "N", type: "number", value: r => r.n }, rows);
  assert.equal(s.kind, "number");
  assert.deepEqual([s.count, s.empty, s.sum, s.avg, s.min, s.max], [3, 1, 12, 4, 2, 6]);
  assert.deepEqual(summaryText(s), { main: "avg 4", sub: "Σ 12 · 1 empty" });
  assert.match(summaryDetail(s, "N"), /average 4, sum 12, min 2, max 6 over 3 of 4; 1 empty/);
});

test("the raw filter value is summed, not the formatted text", () => {
  const s = summarize({ id: "n", header: "N", type: "number", value: r => (r.n == null ? "" : r.n + " ms"), filterValue: r => r.n }, rows);
  assert.equal(s.sum, 12);
});

test("untyped columns holding only numbers are numeric", () => {
  assert.equal(summarize({ id: "n", header: "N", value: r => r.n }, rows).kind, "number");
});

test("the text filter type allows numeric inference but a level type keeps displayed categories", () => {
  const column = { id: "score", header: "Score", value: n => `Grade ${n}`, filterValue: n => n };
  assert.deepEqual(summarize({ ...column, type: "text" }, [2, 1, 2]), {
    kind: "number", total: 3, empty: 0, count: 3, sum: 5, avg: 5 / 3, min: 1, max: 2,
  });
  assert.deepEqual(summarize({ ...column, type: "level" }, [2, 1, 2], 1), {
    kind: "distribution", total: 3, empty: 0,
    buckets: [{ value: "Grade 2", count: 2 }, { value: "Grade 1", count: 1 }],
  });
});

test("level and status presentations keep their labels when filter values are numeric", () => {
  const column = { id: "grade", header: "Grade", value: row => row.label, filterValue: row => row.code };
  const grades = [{ code: 2, label: "Gold" }, { code: 1, label: "Bronze" }, { code: 2, label: "Gold" }];
  const expected = {
    kind: "distribution", total: 3, empty: 0,
    buckets: [{ value: "Gold", count: 2 }, { value: "Bronze", count: 1 }],
  };
  assert.deepEqual(summarize({ ...column, presentation: "level" }, grades, 1), {
    ...expected,
    buckets: [{ value: "Gold", count: 2, tone: "gold" }, { value: "Bronze", count: 1, tone: "bronze" }],
  });
  assert.deepEqual(summarize({ ...column, presentation: "status" }, grades, 1), expected);
  assert.deepEqual(summarize({ ...column, status: () => "fail" }, [
    { code: "g", label: "Gold" }, { code: "b", label: "Bronze" }, { code: "g", label: "Gold" },
  ]), expected);
});

test("a mixed untyped column retains its labels instead of coercing them to numbers", () => {
  const column = { id: "label", header: "Label", value: value => value };
  const s = summarize(column, [1, 2, "3"]);
  assert.equal(s.kind, "distribution");
  assert.deepEqual(s.buckets, ["1", "2", "3"].map(value => ({ value, count: 1 })));
});

test("untyped non-finite raw values prevent numeric inference", () => {
  const column = { id: "n", header: "N", value: row => row.label, filterValue: row => row.raw };
  assert.deepEqual(summarize(column, [{ raw: 1, label: "One" }, { raw: Infinity, label: "Unbounded" }]), {
    kind: "distribution", total: 2, empty: 0,
    buckets: [{ value: "One", count: 1 }, { value: "Unbounded", count: 1 }],
  });
});

test("numeric columns count zero and numeric strings, and omit non-finite values", () => {
  const column = { id: "n", header: "N", type: "number", value: value => value };
  const s = summarize(column, ["2.5", false, -7, Infinity, NaN, "bad", [], undefined]);
  assert.deepEqual(s, { kind: "number", total: 8, count: 3, empty: 5, sum: -4.5, avg: -1.5, min: -7, max: 2.5 });
  assert.deepEqual(summaryText(s), { main: "avg -1.5", sub: "Σ -4.5 · 5 empty" });
  assert.deepEqual(summarize(column, [null, NaN, "bad"]), { kind: "empty", total: 3 });
});

test("numeric summaries preserve the first zero at tied extrema", () => {
  const column = { id: "n", header: "N", type: "number", value: n => n };
  const s = summarize(column, [0, -0]);
  assert.deepEqual(s, { kind: "number", total: 2, count: 2, empty: 0, sum: 0, avg: 0, min: 0, max: 0 });
  assert.equal(summaryDetail(s, "N"), "N: average 0, sum 0, min 0, max 0 over 2 of 2");
});

test("numeric labels round fractions and group thousands without an empty suffix", () => {
  const column = { id: "n", header: "N", type: "number", value: n => n };
  const s = summarize(column, [1234.567, -3.125, 12.345]);
  assert.deepEqual(summaryText(s), { main: "avg 414.6", sub: "Σ 1,243.8" });
  assert.equal(summaryDetail(s, "N"), "N: average 414.6, sum 1,243.8, min -3.1, max 1,234.6 over 3 of 3");
});

test("levels follow the level order and carry their tone", () => {
  const s = summarize({ id: "l", header: "Level", type: "level", presentation: "level", levels: ["none", "bronze", "silver", "gold"], value: r => r.level }, rows);
  assert.equal(s.kind, "distribution");
  assert.deepEqual(s.buckets, [{ value: "bronze", count: 2, tone: "bronze" }, { value: "gold", count: 1, tone: "gold" }]);
  assert.equal(s.empty, 1);
  assert.deepEqual(summaryText(s), { main: "bronze 2 · gold 1", sub: "1 empty" });
});

test("displayed levels match case-insensitively and unknown levels come last", () => {
  const column = {
    id: "level", header: "Level", type: "level", presentation: "level",
    levels: ["bronze", "gold"], value: value => value,
  };
  const s = summarize(column, ["GOLD", "GOLD", "BRONZE", "UNSCORED", "UNSCORED", "UNSCORED", "PENDING"], 1);
  assert.equal(s.kind, "distribution");
  assert.deepEqual(s.buckets, [
    { value: "BRONZE", count: 1, tone: "bronze" },
    { value: "GOLD", count: 2, tone: "gold" },
    { value: "UNSCORED", count: 3, tone: "unscored" },
    { value: "PENDING", count: 1, tone: "pending" },
  ]);
});

test("booleans read yes then no, and statuses take their key as tone", () => {
  const b = summarize({ id: "ok", header: "OK", type: "boolean", value: value => value },
    [false, false, "unknown", "unknown", "unknown", true], 1);
  assert.deepEqual(b.buckets.map(x => [x.value, x.count]), [["yes", 1], ["no", 2], ["unknown", 3]]);
  const st = summarize({ id: "s", header: "Status", presentation: "status", status: r => r.status, value: r => r.status.toUpperCase() }, rows);
  assert.deepEqual(st.buckets, [{ value: "PASS", count: 3, tone: "pass" }, { value: "FAIL", count: 1, tone: "fail" }]);
});

test("plain text uses count order even for yes and no labels", () => {
  const column = { id: "t", header: "Text", value: value => value };
  const s = summarize(column, ["yes", "no", "no"]);
  assert.deepEqual(s, {
    kind: "distribution", total: 3, empty: 0,
    buckets: [{ value: "no", count: 2 }, { value: "yes", count: 1 }],
  });
});

test("many distinct texts are counted, with the most common kept for the detail", () => {
  const column = { id: "t", header: "Text", value: value => value };
  const values = ["other", "gamma", "top", "beta", "delta", "alpha", "extra", "top", "gamma", "top", "beta", "alpha"];
  const s = summarize(column, [...values, ""]);
  assert.deepEqual(s, {
    kind: "distinct", total: 13, empty: 1, distinct: 7,
    common: [{ value: "top", count: 3 }, { value: "alpha", count: 2 }, { value: "beta", count: 2 }],
  });
  assert.deepEqual(summaryText(s), { main: "7 distinct", sub: "1 empty" });
  assert.equal(summaryDetail(s, "Text"), "Text: 7 distinct values in 12, 1 empty; most common top (3), alpha (2), beta (2)");
  const complete = summarize(column, values);
  assert.deepEqual(summaryText(complete), { main: "7 distinct", sub: undefined });
  assert.equal(summaryDetail(complete, "Text"), "Text: 7 distinct values in 12; most common top (3), alpha (2), beta (2)");
});

test("few distinct texts are a distribution; more than two values say how many more", () => {
  const s = summarize({ id: "t", header: "Text", value: r => r.t }, [{ t: "x" }, { t: "x" }, { t: "y" }, { t: "z" }]);
  assert.equal(s.kind, "distribution");
  assert.equal(summaryText(s).main, "x 2 · y 1 · +1");
});

test("a single complete bucket has no extra separator or empty count", () => {
  const column = { id: "t", header: "Text", value: value => value };
  const s = summarize(column, ["x", "x"]);
  assert.deepEqual(summaryText(s), { main: "x 2", sub: undefined });
  assert.equal(summaryDetail(s, "Text"), "Text: x 2 of 2");
});

test("all-empty columns say so, and columns with their own aggregate are left alone", () => {
  const s = summarize({ id: "x", header: "X", value: () => "" }, rows);
  assert.deepEqual(s, { kind: "empty", total: 4 });
  assert.deepEqual(summaryText(s), { main: "all empty" });
  assert.equal(summaryDetail(s, "X"), "X: empty in all 4");
  assert.equal(summarize({ id: "x", header: "X", value: () => 1, aggregate: "count" }, rows), undefined);
});

test("the category limit is inclusive and arrays have readable labels", () => {
  const column = { id: "tags", header: "Tags", value: row => row.label, filterValue: row => row.raw };
  const tagged = [
    { raw: ["a", "b"], label: ["a", "b"] },
    { raw: ["z"], label: ["z"] },
    { raw: [], label: "Empty" },
    { raw: ["hidden"], label: "" },
  ];
  const s = summarize(column, tagged, 2);
  assert.deepEqual(s, {
    kind: "distribution", total: 4, empty: 2, buckets: [{ value: "a, b", count: 1 }, { value: "z", count: 1 }],
  });
  assert.deepEqual(summaryText(s), { main: "a, b 1 · z 1", sub: "2 empty" });
  assert.equal(summaryDetail(s, "Tags"), "Tags: a, b 1 of 4, z 1 of 4, empty 2 of 4");
  assert.equal(summarize(column, tagged, 1).kind, "distinct");
});
