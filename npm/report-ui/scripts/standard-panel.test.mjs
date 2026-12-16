import assert from "node:assert/strict";
import test from "node:test";
import { modelSections, origin, panelRoute, selectedPanel } from "../src/lib/standard-panel.ts";

test("a view is a reversible link on the same definition, including scope and filters", () => {
  const path = "scorecard/" + encodeURIComponent("@org%2Fteam/health");
  const fields = { scope:"@org/team", q:"a + b & c", rule:"lint/x", level:"bronze", edition:"abc" };
  let query = { ...fields, panel:"retired", empty:undefined };
  assert.equal(selectedPanel(query), "results");
  for (const panel of ["definition", "quality", "results"]) {
    const [target,params] = panelRoute(path,query,panel).split("?");
    assert.equal(target,path);
    query = Object.fromEntries(new URLSearchParams(params));
    assert.equal(selectedPanel(query),panel);
    assert.deepEqual(query,panel === "results" ? fields : { ...fields,panel });
  }
  assert.equal(panelRoute(path,{panel:"quality"},"results"),path);
});

test("a publisher and local name do not prove adoption or authorship", () => {
  const def = { name:"@org/ci",card:{} };
  const data = { portal:"Federation", sources:{org:{title:"Team"}}, itemSources:{"@org/ci":"org"},
    publishedCards:{"@org/ci":{name:"ci"}}, sharedStandards:{other:{scorecards:["ci"]}} };
  assert.deepEqual(origin(data,def),{ key:"org",publisher:"Team",name:"ci",standard:undefined });
  const standard = {title:"Review",version:"2.0"};
  assert.equal(origin(data,{...def,card:{standard}}).standard,standard);
  assert.equal(origin(data,{name:"ci",card:{}}).standard,data.sharedStandards.other);
  assert.equal(origin(data,{name:"ci",card:{}}).publisher,"Federation");
});

test("model sections are partitioned once and preserve other blocks and ordering", () => {
  const ids = ["what","good","own","actions","better","relate","fields","extension"];
  const spec = {template:"model",sections:ids.map(id => ({id}))};
  const selected = panel => modelSections(spec,panel).sections.map(s => s.id);
  assert.deepEqual(selected("definition"),["what"]);
  assert.deepEqual(selected("results"),["own","actions","relate","fields","extension"]);
  assert.deepEqual(selected("quality"),["good","better"]);
  assert.equal(spec.sections.length,ids.length);
});
