import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { register } from "node:module";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import ts from "typescript";

register("./ts-resolve.mjs",import.meta.url);
const { aggregateReport } = await import("../src/lib/federation.ts");
const { publications } = await import("../stories/publication-fixture.ts");
const { traceResult } = await import("../src/model/practices.ts");
const { lineage, publicationCounts, publicationTrace } = await import("../src/model/subjects.ts");
const { comparisonPage } = await import("../src/model/comparison.ts");
const { inventory, inventoryPage, inventorySummary } = await import("../src/model/inventory.ts");
const { qualityDetail, qualityIndex, qualityPage, standardReviews } = await import("../src/model/quality.ts");
const left = 'child:["garden"]', right = 'child:["harbor"]';
const wire = value => JSON.parse(JSON.stringify(value));

test("report models can run off-device without routing, Vue, browser globals or sibling features", () => {
  const root = new URL("../src/model/",import.meta.url);
  const dependencies = {
    inventory:["subjects","page"], quality:["subjects","page","observations"],
    practices:["subjects","observations"], comparison:["practices","page","subjects"],
  };
  for (const name of readdirSync(root)) {
    assert.match(name,/^[\w-]+\.ts$/);
    const file = ts.createSourceFile(name,readFileSync(new URL(name,root),"utf8"),ts.ScriptTarget.Latest,true);
    function check(node) {
      if ((ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) && node.moduleSpecifier) {
        const path = node.moduleSpecifier.text;
        const allowed = dependencies[name.slice(0,-3)] ?? [];
        const shared = path === "../types" && node.importClause?.isTypeOnly ||
          path === "@seikika/ui/standard-role" && ["inventory.ts","quality.ts"].includes(name);
        assert.ok(shared || allowed.some(dep => "./"+dep === path), name+" depends on "+path);
      }
      if (ts.isIdentifier(node)) {
        assert.doesNotMatch(node.text,/^(window|document|navigator|localStorage|sessionStorage|globalThis|fetch|require)$/u,name);
      }
      assert.notEqual(node.kind,ts.SyntaxKind.ImportKeyword,name);
      ts.forEachChild(node,check);
    }
    check(file);
  }
});

test("inventory and quality have independent, paged JSON answers", () => {
  const fixture = name => aggregateReport(JSON.parse(readFileSync(new URL("../fixtures/"+name+".json",import.meta.url))));
  const work = fixture("openfga");
  const entries = inventory(work);
  assert.equal(wire(inventorySummary(work,entries)).counts.GoFile,286);
  const page = wire(inventoryPage(entries,{group:"GoFile",page:"999"}));
  assert.deepEqual([page.page,page.pages,page.paths,page.rows.length],[24,24,286,10]);
  const data = fixture("s4s");
  const reviews = standardReviews(data);
  const index = qualityIndex(reviews);
  const failed = wire(qualityPage(index,{outcome:"fail"}));
  assert.ok(failed.matches > 0);
  assert.equal(failed.matches,reviews.filter(row => row.totals.fail).length);
  assert.ok(failed.rows.length <= 15 && failed.rows.every(row => !("reviews" in row)));
  const id = failed.rows[0].id;
  const item = qualityPage(index,{entity:id}).item;
  assert.equal(wire(qualityDetail(data,item)).reviews.length,item.reviews.length);
  assert.equal(qualityPage(index,{outcome:"unrated"}).rows.some(row => row.totals.total),false);
});

test("two-source query skips every unrelated policy and score, including invalid selections", () => {
  const data = aggregateReport(publications);
  for (const table of [data.scorecards,data.publishedCards,data.scores]) {
    for (const key of Object.keys(table)) if (![left,right].includes(data.itemSources[key])) {
      Object.defineProperty(table,key,{ get() { return assert.fail("unrelated record "+key); } });
    }
  }
  assert.equal(comparisonPage(data,{left,right,scope:left}),undefined);
  assert.equal(comparisonPage(data,{left,right:"__proto__"}),undefined);
  const summary = wire(comparisonPage(data,{left,right}));
  assert.equal(summary.shared,1);
  assert.doesNotMatch(JSON.stringify(summary),/README.md|evidence|fields/);
  const {card,key:rule} = summary.rows[0];
  const selected = wire(comparisonPage(data,{left,right,card,rule}));
  assert.deepEqual(selected.detail.sides.map(side => side.pager.rows[0].state),["pass","skipped"]);
  assert.equal(comparisonPage(data,{left,right,card:"@east/instructions",rule}).detail,undefined);
});

// Test adapter only. Index normalized facts after federation has resolved
// aliases and policy identities. Never recompute those from two raw children.
test("SQLite can supply just the selected publishers for the same comparison", () => {
  const data = aggregateReport(nested());
  const left = leaf;
  const db = new DatabaseSync(":memory:");
  try {
    db.exec("CREATE TABLE cards(source TEXT, id TEXT, payload TEXT, PRIMARY KEY(source,id))");
    const put = db.prepare("INSERT INTO cards VALUES (?,?,?)");
    for (const [id,card] of Object.entries(data.publishedCards)) {
      put.run(data.itemSources[id],id,JSON.stringify([data.scorecards[id],card,data.scores[id],data.unassessed?.[id]]));
    }
    const rows = db.prepare("SELECT * FROM cards WHERE source IN (?,?) ORDER BY rowid").all(left,right);
    assert.ok(rows.length < Object.keys(data.publishedCards).length);
    const slice = {
      sources:Object.fromEntries([left,right].flatMap(id => lineage(data,id).map(key => [key,data.sources[key]]))),
      scorecards:{}, publishedCards:{}, scores:{}, itemSources:{}, unassessed:{},
    };
    for (const {source,id,payload} of rows) {
      slice.itemSources[id] = source;
      [slice.scorecards[id],slice.publishedCards[id],slice.scores[id],slice.unassessed[id]] = JSON.parse(payload);
    }
    const ids = new Set(Object.values(slice.scores).flatMap(scores => Object.keys(scores)));
    for (const key of ["entityOverview","entitySources","entityObservations","entities"]) {
      slice[key] = Object.fromEntries([...ids].map(id => [id,data[key]?.[id]]));
    }
    for (const selection of [{left,right},{left:right,right:left}]) {
      const pair = comparisonPage(data,selection);
      for (const row of [null,...pair.rows]) {
        const query = {...selection,card:row?.card,rule:row?.key};
        assert.deepEqual(wire(comparisonPage(slice,query)),wire(comparisonPage(data,query)));
      }
    }
  } finally { db.close(); }
});

const leaf = 'child:["region","garden"]';
function nested() {
  const doc = structuredClone(publications);
  const garden = doc.children[0];
  const asOf = "2026-11-01T10:00:00Z";
  garden.source = { status:"fresh", asOf, commit:"abc", privateToken:"never copy" };
  garden.report.entities["service:garden"].provenance = {tests:"connector:inventory"};
  doc.children[0] = { key:"region", title:"Region",
    source:{status:"stale",asOf,acceptedAt:"2026-12-17T10:00:00Z",maxStaleness:"7d"},
    report:{ portal:"Region", catalog:{}, scorecards:{}, scores:{}, children:[garden] } };
  return doc;
}

test("a recent delivery cannot erase stale data or the parent that flagged it", () => {
  const data = aggregateReport(nested());
  const pair = comparisonPage(data,{left:leaf,right});
  const [trace,legacy] = pair.traces;
  assert.deepEqual(trace.hops.map(h => h.status),["fresh","stale"]);
  assert.equal(trace.attention.recipient,publications.portal);
  assert.equal(trace.attention.maxStaleness,"7d");
  assert.equal(trace.attention.acceptedAt,"2026-12-17T10:00:00Z");
  assert.equal(trace.asOf,"2026-11-01T10:00:00Z");
  assert.ok(legacy.unknown && !legacy.attention);
  assert.doesNotMatch(JSON.stringify(pair),/never copy/);
  const counts = publicationCounts(data,'child:["region"]');
  assert.equal(counts.direct,0);
  assert.equal(counts.children[0][0],leaf);
  assert.equal(counts.inherited,Object.values(data.entitySources).filter(x=>x.source===leaf).length);
  const [card] = traceResult(data).filter(c => c.source===leaf && c.rules.includes("documented"));
  const result = traceResult(data,card.card,"documented","@region/garden/service:garden");
  assert.deepEqual(result.trace,trace);
  assert.equal(result.results[0].state,"pass");
  assert.deepEqual(result.results[0].input,{ field:"tests",value:"yes",origin:"connector:inventory" });
  assert.deepEqual(result.results[0].evidence,["README.md"]);
  assert.equal(result.results[0].original,"service:garden");
  assert.throws(()=>traceResult(data,card.card,"documented","service:garden"));
  assert.throws(()=>traceResult(data,"__proto__"));
  assert.throws(()=>traceResult(data,card.card,"constructor"));
  assert.ok(publicationTrace({sources:{[leaf]:data.sources[leaf]}},leaf).incomplete);
});

test("retained reports survive failed refresh, unavailable publications cannot be selected", () => {
  const doc = nested();
  doc.children[1].source = {status:"fresh",error:"refresh timed out"};
  const data = aggregateReport(doc);
  const pair = comparisonPage(data,{left:leaf,right});
  assert.equal(pair.traces[1].attention.refreshError,"refresh timed out");
  assert.equal(pair.shared,1);
  assert.equal(comparisonPage(data,{left:leaf,right:'child:["missing"]'}),undefined);
});

test("a different threshold explains a split without manufacturing a shared verdict", () => {
  const doc = nested();
  const b = doc.children[1].report;
  b.scorecards.instructions = structuredClone(b.scorecards.instructions);
  b.scorecards.instructions.rules.documented.check = "entity.tests == 'sometimes'";
  const pair = comparisonPage(aggregateReport(doc),{left:leaf,right});
  const variants = pair.rows.filter(row => row.variant);
  assert.equal(pair.shared,0);
  assert.equal(variants.length,2);
  assert.equal(variants[0].variant.card,variants[1].card);
  assert.equal(variants[1].variant.difference,"Different checks");
  assert.notEqual(variants[0].variant.check,variants[1].variant.check);
});

test("standalone reports have no invented receipt and preserve raw outcomes", () => {
  const doc = structuredClone(publications.children[0].report);
  doc.publication = {asOf:"2026-12-16T00:00:00Z"};
  const answer = traceResult(aggregateReport(doc),"instructions","documented");
  assert.equal(answer.trace.asOf,doc.publication.asOf);
  assert.ok(answer.trace.unknown && !answer.trace.hops.length);
  assert.equal(answer.results[0].reportedOutcome,"pass");
  assert.equal(answer.results[0].input.value,"yes");
});

test("agents can check a real Share finding link offline, and wrong claims return no evidence", async () => {
  const { fingerprint, findingLink } = await import("../src/lib/snapshot-identity.ts");
  const report = fileURLToPath(new URL("../fixtures/openfga.json",import.meta.url));
  const reader = fileURLToPath(new URL("reader.mjs",import.meta.url));
  const edition = await fingerprint(JSON.parse(readFileSync(report,"utf8")));
  const entity = "workflow:.github/workflows/claude-code-review.yaml";
  const route = "overview?"+new URLSearchParams({view:"outcomes",outcome:"fail",card:"ci-security",rule:"pinned-to-sha",entity});
  const link = "https://example.invalid/#"+findingLink(route,edition).route;
  const run = href => spawnSync(process.execPath,[reader,"finding",report,href],{encoding:"utf8"});
  const result = run(link);
  assert.ifError(result.error);
  assert.equal(result.status,0,result.stderr);
  const answer = JSON.parse(result.stdout);
  assert.equal(answer.edition,edition);
  assert.equal(answer.answer.results.length,1);
  assert.equal(answer.answer.results[0].state,"fail");
  assert.match(answer.answer.results[0].evidence[0],/line 18/);
  for (const invalid of [link.replace(edition,"deadbeef"),link.replace(edition,""),
    link.replace("outcome=fail","outcome=pass"),link+"&scope=missing"]) {
    const rejected = run(invalid);
    assert.ifError(rejected.error);
    assert.notEqual(rejected.status,0);
    assert.equal(rejected.stdout,"");
  }
});

test("nominal passes without judgment and waivers do not turn green in a comparison", () => {
  const doc = structuredClone(publications);
  const source = doc.children[0].report;
  source.scorecards.instructions.rules.documented.basis = "judged";
  const card = "@garden/instructions", rule = "documented";
  for (const [raw,status] of [["pass","unassessed"],["waived","waived"]]) {
    source.unassessed = {instructions:raw === "pass" ? ["service:garden"] : []};
    source.scores.instructions["service:garden"].rules.documented = raw;
    const data = aggregateReport(doc);
    const side = comparisonPage(data,{left,right,card,rule}).detail.sides[0];
    assert.equal(side.counts.pass,0);
    assert.equal(side.counts.unknown,1);
    assert.equal(side.pager.rows[0].exception,status);
    const row = traceResult(data,card,rule).results[0];
    assert.equal(row.reportedOutcome,raw);
    assert.equal(row.state,status);
  }
});
