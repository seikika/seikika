import assert from "node:assert/strict";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { publications } = await import("../stories/publication-fixture.ts");
const { aggregateReport } = await import("../src/lib/federation.ts");
const { directory, compare } = await import("../src/lib/federation-directory.ts");
const { comparePublications, compareSources, pairSummary } = await import("../src/lib/publication-comparison.ts");
const { parseHash } = await import("../src/lib/routes.ts");
const { configureRouting, routeOfUrl } = await import("../src/lib/nav.ts");
const source = name => "child:" + JSON.stringify([name]);
const left = source("garden");
const right = source("harbor");
const index = directory(aggregateReport(publications));

test("matching checks compare actual outcomes, with gaps kept distinct from skipped or failed", () => {
  const pair = comparePublications(index,left,right);
  assert.equal(pair.shared,1);
  assert.equal(pair.different,1);
  assert.equal(pair.rows.length,2);
  assert.deepEqual(pairSummary(pair,["Garden","Harbor"]),["1 passed for Garden and skipped for Harbor","1 only from Garden"]);
  assert.deepEqual(pairSummary(comparePublications(index,right,left),["Harbor","Garden"]),
    ["1 skipped for Harbor and passed for Garden","1 only from Garden"]);
  const [shared,extra] = pair.rows;
  assert.deepEqual(shared.practice.items.map(r=>r.state),["pass","skipped"]);
  assert.equal(shared.practice.publishers.size,2);
  assert.equal(extra.shared,false);
  assert.deepEqual(extra.counts,[{pass:0,fail:1,unknown:0,skipped:0},{pass:0,fail:0,unknown:0,skipped:0}]);
  assert.equal(index.groups.find(g=>g.name==="instructions").items.length,5);
  assert.equal(comparePublications(index,left,source("west")).different,0);
  assert.equal(comparePublications(index,source("east"),source("stream")).rows[0].counts[0].unknown,1);
});

test("same name with a changed condition or version does not create a shared standard", () => {
  const doc = structuredClone(publications);
  doc.children[1].report.scorecards.instructions = {...doc.children[1].report.scorecards.instructions,appliesTo:"true"};
  const result = comparePublications(directory(aggregateReport(doc)),left,right);
  assert.equal(result.shared,0);
  assert.equal(result.rows.length,3);
  const published = aggregateReport(publications);
  published.scorecards["@garden/instructions"] = {...published.scorecards["@garden/instructions"],standard:{id:"example",version:"2"}};
  assert.equal(comparePublications(directory(published),left,right).shared,0);
});

test("unavailable, removed, duplicate and out-of-scope publishers cannot widen a comparison", () => {
  for (const id of [left, "",undefined,"stale",source("missing"),"__proto__"]) {
    assert.equal(comparePublications(index,left,id),undefined);
  }
  assert.equal(comparePublications(directory(aggregateReport(publications),left),left,right),undefined);
});

test("publisher identity survives duplicate titles and multiple records per definition", () => {
  const doc = structuredClone(publications);
  const a = doc.children[0].report;
  doc.children[1].title = doc.children[0].title;
  a.catalog.Service.push("service:second");
  a.scores.instructions["service:second"] = {level:"none",rules:{documented:"fail"}};
  const pair = comparePublications(directory(aggregateReport(doc)),left,right);
  assert.equal(pair.sources[0][1].title,pair.sources[1][1].title);
  assert.equal(pairSummary(pair,["One","Two"]),undefined);
  assert.equal(pair.sources[0][0],left);
  assert.equal(pair.sources[1][0],right);
  assert.deepEqual(pair.rows[0].counts[0],{pass:1,fail:1,unknown:0,skipped:0});
  assert.equal(pair.rows[0].counts[1].skipped,1);
});

test("both routing modes preserve reserved characters through comparison and detail links", () => {
  const a = source("team/a + #?&%");
  for (const mode of ["hash","path"]) {
    configureRouting({mode,base:"/hub"});
    for (const href of [compareSources(a,right),compare(index.groups[0],{left:a,right})]) {
      const url = new URL(href,"https://example.test/hub/");
      const {query} = parseHash(routeOfUrl(url));
      assert.equal(query.left,a);
      assert.equal(query.right,right);
      assert.equal(query.view,"practices");
    }
  }
});
