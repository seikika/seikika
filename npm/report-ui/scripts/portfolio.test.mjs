import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { capture, changes, connections, finish, network, savedViews } = await import("../src/lib/portfolio.ts");
const { parseHash } = await import("../src/lib/routes.ts");
const sample = JSON.parse(readFileSync(new URL("../fixtures/openfga.json",import.meta.url)));

test("a published relationship follows a visible item in both directions", () => {
  const groups = network(sample);
  assert.equal(groups[0].relation,"usesAction");
  assert.equal(groups[0].pairs.size,52);
  const [a,b] = groups[0].pairs.values().next().value;
  assert.ok(connections(sample,a).edges.some(e => e.peer === b && e.direction === "outgoing"));
  assert.ok(connections(sample,b).edges.some(e => e.peer === a && e.direction === "incoming"));
  assert.throws(() => connections(sample,"unpublished"));
  const subset = {...sample,catalog:{Workflow:[a]}};
  assert.equal(network(subset).length,0);
  assert.deepEqual(connections(subset,a).edges,[]);
  assert.equal(parseHash("#overview?view=network&edge=x%2Fy").query.edge,"x/y");
});

test("campaign targets round up and missing rows cannot imply completion", () => {
  const plan = finish(sample.campaigns["go-panics-zero"]);
  assert.equal(plan.needed,23);
  assert.equal(plan.remaining.length,23);
  assert.equal(plan.complete,true);
  assert.equal(finish({ inScope:0, meeting:0 }),null);
  const short = finish({ inScope:7, targetPercent:80, meeting:5 });
  assert.equal(short.required,6);
  assert.equal(short.needed,1);
  assert.equal(short.complete,false);
  assert.equal(finish({ inScope:7, targetPercent:80, meeting:6 }).needed,0);
});

test("history distinguishes changed evidence, changed rules and changed cohorts", () => {
  const old = capture(sample,"before");
  assert.equal(old.results.length,1304);
  assert.equal(changes(old,old).unchanged,1304);
  const next = structuredClone(old);
  const set = (from,to) => { next.results.find(row => row[3] === from)[3] = to; };
  set("fail","pass");
  set("unknown","pass");
  next.results.pop();
  next.results.push(["ci-security","zizmor-clean","new","fail"]);
  const delta = changes(old,next);
  assert.deepEqual(delta.rows.map(x => x.change).sort(),["Added","Evidence changed","Recovered","Removed"]);
  const changed = structuredClone(sample);
  changed.scorecards["ci-security"].rules["zizmor-clean"].check = "false";
  const diffs = changes(old,capture(changed,"later")).rows;
  assert.ok(diffs.length && diffs.every(x => x.change === "Rule changed"));
  assert.throws(() => changes(old,{...next,portal:"other"}));
  assert.throws(() => changes(old,{...next,results:[next.results[0],next.results[0]]}));
  assert.throws(() => changes(old,{...next,format:"v0"}));
  assert.throws(() => capture({...sample,viewer:"private"},"name"));
  assert.throws(() => capture({...sample,sources:{}},"name"));
});

test("device preferences admit report routes, never arbitrary locations or action links", () => {
  const rows = ["catalog/Doc?view=grid","https://example.org","entity/../x","actions","catalog/%2E%2E/report","//example.org"];
  assert.deepEqual(savedViews(JSON.stringify(rows.map(route => ({route,title:"view"})))),[{route:rows[0],title:"view"}]);
  assert.deepEqual(savedViews("invalid"),[]);
});
