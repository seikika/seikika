import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { briefing, byRule, buckets, mapHref } = await import("../src/lib/briefing.ts");
const { summarize } = await import("../src/lib/summary.ts");
const { configureRouting, routeOfUrl } = await import("../src/lib/nav.ts");
const { parseHash } = await import("../src/lib/routes.ts");
const { sideReport } = await import("../src/lib/roles.ts");

function snapshot(name) {
  return JSON.parse(readFileSync(new URL("../fixtures/" + name + ".json", import.meta.url)));
}

for (const [name, expected, leader] of [
  ["openfga", [97, 66, 0, 0, 1141], 28],
  ["s4s", [786, 206, 119, 1, 10293], 231],
]) test(name + " work only, from each cell to every item", () => {
  const data = sideReport(snapshot(name), "standard");
  const { rows, checks } = summarize(data);
  const { lead, sum, columns } = briefing(rows);
  assert.equal(lead.counts.fail, leader);
  assert.deepEqual(buckets.map(k => sum[k]), expected);
  assert.equal(sum.pass + sum.waived, checks.pass);
  assert.equal(sum.total, expected.reduce((a, b) => a + b));
  for (const row of rows.filter(r => !r.compare)) {
    for (const k of columns) {
      const count = byRule(data, row.name, k).reduce((n, [, ids]) => n + ids.length, 0);
      assert.equal(count, row.counts[k], row.name + " " + k);
    }
  }
});

test("unreviewed decisions cannot turn green, skips and comparisons have no weight", () => {
  const card = { levels: ["bronze"], rules: { review: { basis: "judged" }, test: {} } };
  const score = { level: "bronze", rules: { review: "pass", test: "waived", skip: "skipped" } };
  const data = { scorecards: { a: card, b: card }, comparisons: { b: {} },
    scores: { a: { x: score, y: { ...score, level: "skipped" } }, b: { x: score } }, unassessed: { a: ["x"] } };
  const brief = briefing(summarize(data).rows);
  assert.deepEqual(brief.sum, { total: 2, waived: 1, vacuous: 1, fail: 0, pass: 0, unknown: 0 });
  assert.equal(brief.first, "vacuous");
  assert.equal(briefing(summarize(snapshot("starter-empty")).rows).sum.total, 0);
});

test("a shared outcome link keeps the publication, card, rule and page separate", () => {
  const input = { scope: "one/two", card: "c&d", outcome: "fail", rule: "x + #/", page: "2", view: "outcomes" };
  for (const mode of ["path", "hash"]) {
    configureRouting({ mode, base: "/report" });
    const url = new URL(mapHref(input.scope, input.card, "fail", input.rule, 2), "https://example.org");
    assert.deepEqual(parseHash(routeOfUrl(url)), { mode: "overview", query: input });
  }
});
