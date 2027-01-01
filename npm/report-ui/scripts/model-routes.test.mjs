import assert from "node:assert/strict";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { canonicalDetailHash, catalogEntityPath, missingTarget, parseHash, reportRoute } = await import("../src/lib/routes.ts");

// A report whose Scorecard kind is drawn on the core's model template (reserved-kinds.md §5), and
// one from before it, where scorecards keep their dedicated view.
function report(template) {
  const id = "scorecard:p/ready";
  return {
    portal: "P", portalName: "p", catalog: { Scorecard: [id], Action: ["action:p/go"] },
    kinds: { Scorecard: { fields: {}, page: template ? { template, sections: [] } : undefined } },
    scorecards: { ready: { title: "Ready", rules: {} } }, scores: {},
    metaDetails: { [id]: { kind: "Scorecard", name: "ready" }, "action:p/go": { kind: "Action" } },
  };
}

test("a model entity's page is its one address", () => {
  const data = report("model");
  assert.equal(catalogEntityPath(data, "scorecard:p/ready"), "entity/scorecard%3Ap%2Fready");
  assert.deepEqual(reportRoute(data, { mode: "scorecard", name: "ready" }), { mode: "entity", id: "scorecard:p/ready", query: undefined });
  assert.equal(reportRoute(data, { mode: "entity", id: "scorecard:p/ready" }).mode, "entity");
  assert.equal(canonicalDetailHash(data, "#scorecard/ready?level=gold"), "#entity/scorecard%3Ap%2Fready?level=gold");
});

test("an action keeps its run page, and an older report its dedicated views", () => {
  const data = report("model");
  assert.equal(catalogEntityPath(data, "action:p/go"), "action/action%3Ap%2Fgo");
  const older = report(undefined);
  assert.equal(catalogEntityPath(older, "scorecard:p/ready"), "scorecard/ready");
  assert.equal(reportRoute(older, { mode: "entity", id: "scorecard:p/ready" }).mode, "scorecard");
  assert.equal(canonicalDetailHash(older, "#scorecard/ready"), "#scorecard/ready");
});

test("a child portal's entity in a parent's report keeps its dedicated view", () => {
  const data = report("model");
  const child = "scorecard:alpha/ready";
  data.catalog.Scorecard.push(child);
  data.scorecards["@alpha/ready"] = { title: "Ready", rules: {} };
  data.metaDetails[child] = { kind: "Scorecard", name: "@alpha/ready" };
  assert.equal(catalogEntityPath(data, child), "scorecard/%40alpha%2Fready");
  assert.equal(reportRoute(data, { mode: "scorecard", name: "@alpha/ready" }).mode, "scorecard");
  assert.equal(canonicalDetailHash(data, "#scorecard/%40alpha%2Fready"), "#scorecard/%40alpha%2Fready");
});

test("a map has its own view on normal catalog and legacy model routes", () => {
  const data = report(undefined);
  const connection = "#entity/scorecard%3Ap%2Fready?view=map";
  assert.equal(canonicalDetailHash(data, connection), connection);
  const route = { mode: "entity", id: "scorecard:p/ready", query: { view: "map" } };
  assert.deepEqual(reportRoute(data, route), route);
  const schema = "#catalog?view=map&focus=Scorecard";
  assert.equal(canonicalDetailHash(data, schema), schema);
  assert.deepEqual(parseHash(schema).query, { view: "map", focus: "Scorecard" });
  assert.deepEqual(parseHash("#catalog?collection=software&view=grid").query, { collection: "software", view: "grid" });
});

test("a name that every object has is a page that does not exist", () => {
  for (const hash of ["#catalog/constructor", "#catalog/__proto__", "#entity/__proto__", "#constructor", "#rule/ready/toString"])
    assert.equal(parseHash(hash).mode, "missing", hash);
  assert.deepEqual(parseHash("#catalog/Component"), { mode: "catalog", kind: "Component", query: {} });
});

test("a declared kind with no entity yet has a page, and an unknown kind has none", () => {
  const data = report("model");
  data.kinds.Group = { fields: {}, reserved: true };
  assert.equal(missingTarget(data, parseHash("#catalog/Group")), null);
  assert.equal(missingTarget(data, parseHash("#catalog/Grup")), "No kind is named “Grup”.");
});

test("a deep link identifies absent evidence instead of opening unrelated standings", () => {
  const missing = (query, extra = {}) => missingTarget({ ...report(), ...extra }, { mode: "overview", query });
  assert.match(missing({ view: "history" }, { viewer: {} }), /saved report/);
  assert.match(missing({ view: "network" }, { sources: {} }), /relationships/);
  assert.match(missing({ view: "study" }), /reader study/);
  assert.equal(missing({ view: "study" }, { readerEvidence: {} }), null);
  for (const query of [{ view: "sources" }, { view: "practices" }, { source: "parent" }, { card: "ready", rule: "owners" }]) {
    assert.match(missing(query), /federation report/);
    assert.equal(missing(query, { publishedCards: {} }), null);
  }
  for (const view of ["history", "network", "outcomes", "standards", "guide", "full"]) {
    assert.equal(missing({ view }), null);
  }
});
