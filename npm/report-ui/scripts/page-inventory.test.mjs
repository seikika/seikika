import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { reportRoutes } from "../src/report-paths.mjs";
import { inspect } from "./page-discovery.mjs";
import { examples, destination } from "./page-stories.mjs";
import { inventory, reconcile, sourceHash } from "./page-inventory.mjs";

test("a new standard view needs its own intent for each subject", () => {
  const routes = new Map();
  inspect("src/lib/standard-panel.ts",'export const panels = ["results","example"] as const;',routes,[]);
  assert.deepEqual([...routes.keys()],["scorecard.example","rule.example"]);
  assert.equal(destination("rule/a/b?scope=team&panel=example",routes),"rule.example");
  assert.equal(destination("scorecard/a?panel=results",routes),"scorecard");
  assert.throws(() => inspect("src/lib/standard-panel.ts","const panels = [dynamic];",routes,[]),/Unclassified/);
});

const doc = `/**
 * Find a project.
 * @pageId overview
 * @task find
 * @audience contributor
 * @alternative search - Use search if the name is known.
 */`;
const router = `function parsePath(h:string) {
  if (!h || h === "overview") return {mode:"overview"};
  if (h.startsWith("new/")) return {mode:"new"};
}`;
const extra = '<script setup lang="ts">const extraViews = ["search"]</script>';
function scan(code) {
  const routes = new Map(), docs = [];
  inspect("src/lib/routes.ts",router,routes,docs);
  inspect("src/PortalApp.vue",extra,routes,docs);
  inspect("src/ReportView.vue",code,routes,docs);
  return reconcile(routes,docs,[],[]);
}

test("a new route, hosted view and query-selected view cannot disappear with the declarations", () => {
  const rows = scan(`<template><div v-if="route.query?.view === 'another'"/></template>`);
  assert.deepEqual(rows.map(x => x.id),["new","overview","overview.another","search"]);
  assert.ok(rows.every(p => p.problems.length));
});

test("read normal and setup scripts and TypeScript without executing code or interpreting strings", () => {
  const routes = new Map(), docs = [];
  const code = doc + '\nexport function page() {throw Error("never execute")}';
  inspect("ui.ts",code,routes,docs);
  inspect("normal.vue",'<script lang="ts">'+code+'</script>',routes,docs);
  inspect("setup.vue",'<script setup lang="ts">'+doc+'\nconst a = 1</script>',routes,docs);
  inspect("literal.ts","const text = "+JSON.stringify(doc),routes,docs);
  assert.deepEqual(docs.map(d=>d.path),["ui.ts","normal.vue","setup.vue"]);
  assert.equal(docs[0].purpose,"Find a project.");
  assert.equal(docs[0].reason,"Use search if the name is known.");
});

test("duplicate, obsolete, missing and self-referencing intent stays visible", () => {
  const scanDocs = d => scan('<script setup lang="ts">'+d+'\nconst a = 1</script>');
  const row = d => scanDocs(d).find(x=>x.id==="overview");
  assert.equal(row(doc).alternativeExists,true);
  assert.match(row(doc+"\n"+doc).problems[0],/Duplicate/);
  assert.equal(row(doc.replace("search -","overview -")).alternativeExists,false);
  assert.equal(row(doc.replace("search -","missing -")).alternativeExists,false);
  assert.equal(row(doc.replace("@task find","")).task,"");
  const stale = scanDocs(doc.replace("@pageId overview","@pageId old")).find(p=>p.id==="old");
  assert.deepEqual(stale.problems,["No matching destination"]);
});

test("a page says whether readers start there, and only its own and nearby sources change its hash", () => {
  const rows = d => scan('<script setup lang="ts">'+d+'\nconst a = 1</script>').find(x=>x.id==="overview");
  assert.equal(rows(doc).entry,false);
  assert.equal(rows(doc.replace("@task find","@task find\n * @entry")).entry,true);
  const files = {
    "ui/Page.vue":'import Row from "./Row.vue"; import { a } from "../lib/words"; import x from "outside";',
    "ui/Row.vue":'import Deep from "./Deep.vue"', "ui/Deep.vue":"deep", "lib/words.ts":"words",
  };
  const hash = changed => {
    const all = {...files,...changed};
    return sourceHash("ui/Page.vue",path=>all[path],path=>path in all);
  };
  assert.equal(hash({}),hash({}));
  assert.notEqual(hash({}),hash({"ui/Row.vue":"changed"}));
  assert.notEqual(hash({}),hash({"lib/words.ts":"changed"}));
  assert.equal(hash({}),hash({"ui/Deep.vue":"changed"}));
});

test("invalid route and source syntax fail the scan instead of reporting a clean empty inventory", () => {
  assert.throws(()=>scan("<script setup>const = 1</script>"), /Cannot parse/);
  assert.throws(()=>inspect("x/lib/routes.ts",router.replace('h.startsWith("new/")','matches(h)'),new Map(),[]),/Unclassified/);
  assert.throws(()=>inspect("x/PortalApp.vue", extra.replace('["search"]','[...dynamic]'),new Map(),[]),/Unclassified/);
});

test("join direct entry examples to review tasks by story ID and keep a missing journey distinct", () => {
  const stories = examples("x/a.stories.ts",`
    import {page} from "./report";
    export default {title:"Pages/Example"};
    export const Start = page(data,"overview");
    export const Unknown = page(data,dynamic());
  `);
  assert.equal(stories.length,1);
  const routes = new Map([["overview",{id:"overview",route:"overview"}]]);
  const linked = reconcile(routes,[],stories,[{scenarios:[{id:"pages-example--start"}]}])[0];
  const removed = reconcile(routes,[],stories,[])[0];
  assert.deepEqual(linked.mapped,["pages-example--start"]);
  assert.deepEqual(removed.stories,linked.stories);
  assert.deepEqual(removed.mapped,[]);
  assert.deepEqual(examples("x/example.stories.ts",'export default {title:"Kit"};export const Demo = page(d,"overview")'),[]);
  assert.equal(destination("catalog?view=grid",routes),"catalog");
  assert.equal(destination("action/checkout",routes),"action");
  assert.equal(destination("overview?view=standards&entity=x",routes),"overview.standards.detail");
});

test("a shared guide URL requires the story to identify the destination", () => {
  const ids = ["overview.guide","federation.guide"];
  const route = "overview?view=guide";
  const routes = new Map(ids.map(id => [id,{id,route}]));
  const scan = tag => reconcile(routes,[],examples("x/a.stories.ts",`
    import {page} from "./report";
    export default {title:"Pages/Example"};
    ${tag}
    export const Guide = page(data,"overview?view=guide&q=code");
  `),[]).filter(p => p.stories.length).map(p => p.id);
  assert.deepEqual(scan(""),[]);
  for (const id of ids) assert.deepEqual(scan("/** @pageId " + id + " */"),[id]);
  assert.throws(() => scan("/** @pageId catalog */"),/Mismatched/);
});

test("real portal declares every observed page and the guide has a route-specific example", () => {
  const {pages,stories} = inventory();
  assert.deepEqual(pages.flatMap(p=>p.problems),[]);
  assert.deepEqual(pages.filter(p=>!(p.task && p.audience && p.purpose && p.alternativeExists && p.reason)).map(p=>p.id),[]);
  const ids = new Set(pages.map(p=>p.id));
  for (const id of ["overview.practices","federation.guide","federation.sources","federation.source","federation.practice","federation.pair"]) {
    assert.ok(pages.find(p=>p.id===id)?.mapped.length,id);
  }
  for (const id of ["overview.guide","federation.guide","actions.run","search","entity.map","catalog.map","scorecard.definition","rule.definition","scorecard.quality","rule.quality"]) assert.ok(ids.has(id),id);
  assert.ok(pages.find(p=>p.id==="overview.guide").mapped.includes("pages-openfga--software-guide"));
  assert.equal(new Set(stories.map(s=>s.id)).size,stories.length);
  const routes = new Map(pages.map(p => [p.id,p]));
  for (const fixture of ["openfga","s4s","s4s-assessments","starter"]) {
    const data = JSON.parse(readFileSync(new URL("../fixtures/" + fixture + ".json",import.meta.url),"utf8"));
    for (const route of reportRoutes(data)) {
      assert.ok(ids.has(destination(route || "overview",routes)),fixture + " " + route);
    }
  }
});
