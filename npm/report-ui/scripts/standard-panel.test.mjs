import assert from "node:assert/strict";
import test from "node:test";
import { modelSections, origin, panelRoute, selectedPanel, testGaps } from "../src/lib/standard-panel.ts";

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
  assert.equal(modelSections(spec,"definition").sections[0].layout,"stack");
  assert.equal(modelSections(spec,"results").sections.find(s => s.id === "fields").collapsed,true);
  const explicit = {sections:[{id:"fields",collapsed:false}]};
  assert.equal(modelSections(explicit,"results").sections[0].collapsed,false);
  assert.equal(spec.sections.length,ids.length);
  assert.equal(spec.sections[0].layout,undefined);
});

test("one test on the scorecard cannot establish rule or level coverage", () => {
  const def = {kind:"scorecard",card:{levels:["bronze","gold"],rules:{a:{},b:{}}}};
  const gaps = fields => testGaps({entities:{subject:{fields}}},"subject",def);
  assert.equal(gaps({tested:true}),"");
  assert.equal(gaps({untestedRules:["stale"],fixtureRealLevels:["other"]}),"");
  assert.equal(gaps({untestedRules:{redacted:true},fixtureRealLevels:null}),"");
  assert.equal(gaps({tested:true,untestedRules:["b"],fixtureRealLevels:["bronze"]}),
    "1 of 2 rules without test expectations. No fixture reaches gold.");
});
