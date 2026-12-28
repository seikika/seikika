import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { browse, guideHref, inventory, pathOverlap, readingPath } = await import("../src/lib/guide.ts");
const { recurringFailures, standardReviews } = await import("../src/lib/standard-review.ts");
const { fingerprint, matchEdition, findingLink } = await import("../src/lib/snapshot-identity.ts");
const { configureRouting } = await import("../src/lib/nav.ts");
const { parseHash } = await import("../src/lib/routes.ts");
const { withMetaCatalog } = await import("../src/lib/meta-catalog.ts");

function report(name) {
  return withMetaCatalog(JSON.parse(readFileSync(new URL("../fixtures/" + name + ".json",import.meta.url))));
}

test("inventory keeps comment-like source text literal for escaped display and search", () => {
  const description = "<!--draft--> <b>pending</b> <!--unfinished";
  const [entry] = inventory({
    catalog:{Unit:["a"]},
    entities:{a:{fields:{title:"  Build  ",description:"  "+description+"  "}}},
  });
  assert.equal(entry.label,"Build");
  assert.equal(entry.description,description);
  assert.ok(entry.terms.includes(description));
});

test("OpenFGA lookup connects the check document to places to read without counting every Staticcheck result", () => {
  const entries = inventory(report("openfga"));
  const overlap = pathOverlap(browse(entries,{}).rows);
  assert.deepEqual(overlap,{first:"StaticcheckFile",size:493,second:"GoFile",other:286,shared:286});
  const topic = browse(entries,{q:"Check"});
  assert.equal(topic.rows[0][0].path,"docs/check/README.md");
  assert.equal(topic.rows[0][0].label,"Check Implementation");
  assert.ok(topic.paths < 100);
  assert.ok(topic.records > topic.paths);
  const peers = topic.rows.find(([r]) => r.path === "internal/graph/check.go");
  assert.equal(peers.length,3);
  assert.ok(topic.rows.indexOf(peers)<12);
  assert.equal(browse(entries,{group:"GoFile"}).paths,286);
  assert.equal(browse(entries,{group:"Unit"}).records,2);
  assert.ok(browse(entries,{focus:"internal/graph",q:"check"}).rows.every(([r]) => r.path.startsWith("internal/graph/")));
});

test("a published reading path stays within the visible catalog and the example revision", () => {
  const data = report("openfga");
  const entries = inventory(data);
  data.readingPath = JSON.parse(readFileSync(new URL("../fixtures/openfga-reading-path.json",import.meta.url)));
  const pin = readFileSync(new URL("../../../examples/openfga-portal/fetch.sh",import.meta.url),"utf8").match(/^COMMIT=([a-f0-9]{40})$/m)[1];
  const tour = readingPath(data,entries,"a/b");
  assert.equal(tour.steps.length,4);
  for (const step of tour.steps) {
    assert.ok(step.href.endsWith("scope=a%2Fb"));
    assert.ok(step.source.url.startsWith("https://github.com/openfga/openfga/blob/"+pin+"/"+step.entry.path+"#L"));
  }
  assert.equal(readingPath(data,entries.filter(e => e.id !== tour.steps[0].id)),undefined);
  assert.equal(readingPath({...data,viewerMethod:"guest"},entries),undefined);
  assert.equal(readingPath({...data,publicCatalog:true},entries),undefined);
  data.readingPath.steps[0].url = "javascript:alert(1)";
  assert.equal(readingPath(data,entries).steps[0].source,undefined);
});

test("only visible work enters the guide and matching names, paths and sources are distinct", () => {
  const catalog = {Asset:["a","b","c","d","e","f","g","h"],Rule:["rule"]};
  const paths = ["./src/core","src/core","src/core","/etc/passwd","..","file://secret","src/../foo","src\\secret"];
  const entities = Object.fromEntries(catalog.Asset.map((id,i) => [id,{fields:{path:paths[i],title:"Same"}}]));
  entities.hidden = {fields:{title:"hidden"}};
  const entries = inventory({catalog,entities,entitySources:{c:{source:"other"}}});
  const {rows,paths:count,folders} = browse(entries,{});
  assert.equal(entries.length,8);
  assert.equal(count,2);
  assert.equal(pathOverlap(rows),undefined);
  assert.deepEqual(folders,[["src",2]]);
  assert.equal(rows.length,7);
  assert.equal(browse(entries,{focus:"src"}).records,3);
  assert.equal(browse(entries,{q:"hidden"}).records,0);
  assert.equal(browse(entries,{group:"constructor"}).records,0);
});

test("explicit source and literal user filters survive path and hash navigation", () => {
  const filters = {q:"c++ & a/b",group:"Doc",focus:"a/b",page:"2"};
  assert.deepEqual(parseHash(guideHref("guide",{scope:""},filters)).query,{view:"guide",scope:"",...filters});
  configureRouting({mode:"path",base:"/portal"});
  try {
    assert.equal(guideHref("guide",{scope:"a/b"},{q:"x & y"}),"/portal/?view=guide&scope=a%2Fb&q=x+%26+y");
  } finally { configureRouting(undefined); }
});

test("an author sees the missing positive expectation even with passing work", () => {
  const data = report("s4s");
  const all = standardReviews(data);
  const id = "rule:seikika/maintainer-docs/cites-sources";
  const item = all.find(row => row.id === id);
  assert.equal(item.totals.fail,1);
  assert.equal(item.totals.pass,10);
  assert.equal(item.reviews[0].level,"silver");
  const first = item.reviews[0].checks[0];
  assert.equal(first.outcome,"fail");
  assert.match(first.evidence[0],/no expectation pins .* == 'pass'/);
  assert.match(first.definition.fix,/fixture/);
  assert.deepEqual(standardReviews(data,id),[item]);
  data.scores["maintainer-docs"] = {};
  assert.deepEqual(standardReviews(data,id),[item]);
  assert.ok(standardReviews(report("openfga")).every(row => !row.totals.total));
});

test("meta checks keep waived, missing, skipped, pending and failed reviews distinct", () => {
  const judged = {basis:"judged"};
  const data = {catalog:{Policy:["a","b","c","d"],Other:["x"]},kinds:{Policy:{model:"rule"}},
    scorecards:{audit:{role:"meta",rules:{j:judged}},work:{role:"standard",rules:{j:judged}}},
    scores:{audit:{a:{level:"gold",rules:{j:"pass",m:"unknown",v:"waived",o:"skipped"}},
      b:{level:"skipped",rules:{j:"fail"}},c:{level:"none",rules:{j:"fail"}}},work:{a:{level:"none",rules:{j:"fail"}}}},
    unassessed:{audit:["a","b"]}};
  const rows = standardReviews(data);
  assert.equal(rows[0].id,"c");
  assert.equal(rows.length,4);
  assert.deepEqual(rows.find(r=>r.id==="a").totals,{total:3,waived:1,vacuous:1,unknown:1,pass:0,fail:0});
  assert.equal(rows.find(r=>r.id==="b").totals.total,0);
  assert.deepEqual(rows.find(r=>r.id==="d").reviews,[]);
  assert.deepEqual(standardReviews(data,"x"),[]);
});

test("recurring definition failures use distinct checks and preserve unknown results in the denominator", () => {
  const check = (name,outcome) => ({name,checks:[{rule:"valid",outcome}]});
  const rows = [{reviews:[check("test","fail"),check("other","fail")]},
    {reviews:[check("test","fail"),check("other","pass")]},{reviews:[check("test","vacuous")]},
    {reviews:[check("test","unknown")]},{reviews:[]}];
  assert.deepEqual(recurringFailures(rows),[{card:"test",rule:"valid",total:4,failed:2}]);
  const data = report("s4s");
  for (const group of recurringFailures(standardReviews(data))) {
    const scores = Object.values(data.scores[group.card]).filter(s => s.level !== "skipped");
    const values = scores.map(s => s.rules[group.rule]);
    // A judged rule that says only that there is no assessment has not failed one.
    const judged = data.scorecards[group.card].rules[group.rule].basis === "judged";
    const absent = s => judged && [s.evidence?.[group.rule] ?? ""].flat().every(line => /^(not (assessed|reviewed)|no current (assessment|review))/i.test(line));
    assert.equal(group.failed,scores.filter(s => s.rules[group.rule] === "fail" && !absent(s)).length);
    assert.equal(group.total,values.filter(v => v && v !== "skipped").length);
  }
});

test("both share buttons pin only individual findings and preserve links to other editions", () => {
  const route = "overview?view=outcomes&card=x&rule=y&outcome=fail&entity=a%2Fb";
  assert.equal(findingLink(route,undefined).state,"pending");
  assert.deepEqual(findingLink(route,""),{route,state:"unbound"});
  const pinned = findingLink(route,"original");
  assert.equal(pinned.state,"match");
  assert.equal(pinned.route,"overview?view=finding&card=x&rule=y&outcome=fail&entity=a%2Fb&edition=original");
  assert.equal(parseHash(pinned.route).query.view,"outcomes");
  assert.equal(findingLink(route+"&edition=original","original").route,pinned.route);
  assert.equal(findingLink(pinned.route.split("&edition")[0],"other").state,"different");
  assert.deepEqual(findingLink(pinned.route,"original"),pinned);
  assert.deepEqual(findingLink(pinned.route,"other"),{...pinned,state:"different"});
  assert.equal(findingLink(route.split("&entity")[0],"original"),undefined);
  assert.equal(findingLink(route.replace("outcomes","standards"),"original"),undefined);
  assert.equal(findingLink(route+"&edition=","original").state,"different");
});

test("a snapshot number cannot identify data and an unavailable hash cannot validate a finding", async () => {
  const a = {snapshot:"22",scores:{card:{id:{evidence:{rule:["original"]}}}}};
  const first = await fingerprint(a);
  assert.match(first,/^[0-9a-f]{64}$/);
  assert.equal(matchEdition(first,await fingerprint(structuredClone(a))),"match");
  a.scores.card.id.evidence.rule[0] = "other";
  assert.equal(matchEdition(first,await fingerprint(a)),"different");
  assert.equal(matchEdition(first,undefined),"pending");
  assert.equal(matchEdition(first,""),"unavailable");
  assert.equal(matchEdition(undefined,first),"unbound");
  assert.equal(matchEdition("",first),"different");
  assert.equal(await fingerprint({...a,viewer:"user:private"}),"");
  assert.equal(await fingerprint({...a,publicCatalog:true}),"");
  assert.equal(parseHash("#overview?view=outcomes&edition="+first).query.edition,first);
});

test("a field guide counts exact labels once per record with empty lists in scope", async () => {
  const {fieldGroups,termExample} = await import("../src/lib/field-guide.ts");
  const kind = "Component";
  const definition = {type:"list",items:"string",description:"Build tools detected in source."};
  const shape = {Component:{fields:{tools:definition}}};
  const rows = [["Go","Go","long".repeat(20),"https://example.org"],["Go","go","long".repeat(20),"https://example.org"],[],["Go"]]
    .map((tools,i)=>({id:String(i),source:String(i),fields:{tools}}));
  const index = {inventory:[{kind,rows}]};
  const data = {sourceKinds:{0:shape,1:shape,2:shape},kinds:shape};
  const [group] = fieldGroups(data,index);
  assert.equal(group.population.length,3);
  rows[0].fields.notes = ["Go test · A different term"];
  rows[1].fields.notes = ["Go · Toolchain"];
  const example = termExample(group.values.get("Go"),"Go");
  assert.equal(example.row.id,"1");
  assert.deepEqual(example.fields,{notes:["Go · Toolchain"]});
  assert.equal(termExample([rows[0]],"Go"),undefined);
  assert.equal(group.observed,2);
  assert.deepEqual([...group.values.keys()],["Go"]);
  assert.deepEqual(group.values.get("Go").map(x => x.id),["0","1"]);
  data.sourceKinds["2"] = {Component:{fields:{tools:{...definition,description:"Observed executions."}}}};
  assert.deepEqual(fieldGroups(data,index),[]);
  assert.deepEqual(fieldGroups({kinds:shape},index),[]);
});
