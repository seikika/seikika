import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { register } from "node:module";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import ts from "typescript";

register("./ts-resolve.mjs",import.meta.url);
const { aggregateReport } = await import("../src/lib/federation.ts");
const { publications } = await import("../stories/publication-fixture.ts");
const { comparisonPage } = await import("../src/model/comparison.ts");
const { inventory, inventoryPage, inventorySummary } = await import("../src/model/inventory.ts");
const { qualityDetail, qualityIndex, qualityPage, standardReviews } = await import("../src/model/quality.ts");
const left = 'child:["garden"]', right = 'child:["harbor"]';
const wire = value => JSON.parse(JSON.stringify(value));

test("report models can run off-device without routing, Vue, browser globals or sibling features", () => {
  const root = new URL("../src/model/",import.meta.url);
  const dependencies = {
    inventory:["subjects","page"], quality:["subjects","page","observations"],
    practices:["subjects"], comparison:["practices","page","subjects"],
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
  const data = aggregateReport(publications);
  const db = new DatabaseSync(":memory:");
  try {
    db.exec("CREATE TABLE cards(source TEXT, id TEXT, payload TEXT, PRIMARY KEY(source,id))");
    const put = db.prepare("INSERT INTO cards VALUES (?,?,?)");
    for (const [id,card] of Object.entries(data.publishedCards)) {
      put.run(data.itemSources[id],id,JSON.stringify([data.scorecards[id],card,data.scores[id]]));
    }
    const rows = db.prepare("SELECT * FROM cards WHERE source IN (?,?) ORDER BY rowid").all(left,right);
    assert.ok(rows.length < Object.keys(data.publishedCards).length);
    const slice = {
      sources:{[left]:data.sources[left],[right]:data.sources[right]},
      scorecards:{}, publishedCards:{}, scores:{}, itemSources:{},
    };
    for (const {source,id,payload} of rows) {
      slice.itemSources[id] = source;
      [slice.scorecards[id],slice.publishedCards[id],slice.scores[id]] = JSON.parse(payload);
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
