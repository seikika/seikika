import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { briefing, byRule, buckets, mapHref, mapRoute, pendingReviews, rulePopulation } = await import("../src/lib/briefing.ts");
const { summarize } = await import("../src/lib/summary.ts");
const { configureRouting, hrefTo, routeOfUrl } = await import("../src/lib/nav.ts");
const { parseHash } = await import("../src/lib/routes.ts");
const { sideReport } = await import("../src/lib/roles.ts");

function snapshot(name) {
  return JSON.parse(readFileSync(new URL("../fixtures/" + name + ".json", import.meta.url)));
}

for (const [name, expected, leader] of [
  ["openfga", [97, 66, 0, 0, 1141], 28],
  ["s4s", [714, 206, 191, 1, 10293], 231],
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
      const groups = byRule(data, row.name, k);
      const count = groups.reduce((n, [, ids]) => n + ids.length, 0);
      for (const [rule, ids] of groups) {
        const {result, excluded} = rulePopulation(data, row.name, rule);
        assert.equal(result[k], ids.length);
        assert.equal(result.total + excluded, Object.keys(data.scores[row.name]).length);
      }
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
  assert.equal(rulePopulation(data, "a", "review").result.vacuous, 1);
  assert.equal(rulePopulation(data, "a", "review").excluded, 1);
  assert.equal(rulePopulation(data, "a", "test").result.waived, 1);
  assert.equal(rulePopulation(data, "a", "skip").result.total, 0);
  assert.equal(briefing(summarize(snapshot("starter-empty")).rows).sum.total, 0);
});

test("a judged rule without an assessment is not a failure, and a failed assessment is", () => {
  const card = { levels: ["bronze"], rules: { review: { basis: "judged" }, test: {} } };
  const fails = line => ({ level: "none", rules: { review: "fail", test: "fail" }, evidence: { review: [line], test: ["not assessed"] } });
  const data = { scorecards: { a: card }, scores: { a: { x: fails("no current assessment"), y: fails("a doubt is open") } } };
  const { fail, vacuous } = briefing(summarize(data).rows).sum;
  assert.deepEqual({ fail, vacuous }, { fail: 3, vacuous: 1 });
  assert.deepEqual(byRule(data, "a", "vacuous"), [["review", ["x"]]]);
});

test("pending reviews count eligible items per scorecard, independent of the number of rules", () => {
  const data = {
    unassessed: { a:["seen","seen","skip","gone"], b:["seen"] },
    scores: { a:{ seen:{level:"bronze"}, skip:{level:"skipped"} }, b:{ seen:{level:"none"} } },
  };
  assert.deepEqual(pendingReviews(data,[{name:"a"},{name:"b"}]), {pending:2, skipped:1});
  const repo = snapshot("s4s");
  const meta = summarize(repo).rows.filter(row => row.sc.role === "meta" && !row.compare);
  assert.deepEqual(pendingReviews(repo,meta), {pending:26, skipped:2});
});

test("a shared outcome link keeps the publication, card, rule and page separate", () => {
  const input = { scope: "one/two", card: "c&d", outcome: "fail", rule: "x + #/", page: "2", view: "outcomes" };
  for (const mode of ["path", "hash"]) {
    configureRouting({ mode, base: "/report" });
    const url = new URL(mapHref(input, input.card, "fail", input.rule, 2), "https://example.org");
    assert.deepEqual(parseHash(routeOfUrl(url)), { mode: "overview", query: input });
    const entity = "workflow:.github/workflows/# %&+?舞.yaml";
    const args = [input, input.card, "fail", input.rule, 1, entity];
    const finding = new URL(mapHref(...args), "https://example.org");
    const query = { ...input };
    delete query.page;
    assert.deepEqual(parseHash(routeOfUrl(finding)), { mode: "overview", query: { ...query, entity } });
    assert.equal(hrefTo(mapRoute(...args)), mapHref(...args));
    const meta = {...input, role:"meta", q:"internal draft"};
    const route = mapRoute(meta,input.card,"fail",input.rule,1,entity);
    assert.deepEqual(parseHash(route).query, {...query, role:"meta", entity});
    assert.equal(parseHash(mapRoute(meta)).query.q, meta.q);
  }
});
