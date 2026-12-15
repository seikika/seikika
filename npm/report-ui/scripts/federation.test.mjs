import assert from "node:assert/strict";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { aggregateReport } = await import("../src/lib/federation.ts");
const { collectionRows } = await import("../src/lib/named-collections.ts");

test("federation preserves named collections and trait scorecards together", () => {
  const child = {
    portal: "Payments",
    catalog: { Service: ["service:payments"], Library: ["library:client"] },
    collections: [{
      name: "software", title: "Software inventory", kinds: ["Service", "Library"],
      columns: ["owner"], members: ["service:payments", "library:client"],
      cardFacts: { "service:payments": ["region"] },
    }],
    scorecards: {
      ownership: { trait: "Ownable", targetKinds: ["Library", "Service"], levels: ["gold"], rules: {} },
      readiness: { kind: "Service", levels: ["gold"], rules: {} },
    },
    scores: { ownership: { "library:client": { level: "gold", rules: {} } } },
  };
  const together = report => aggregateReport({
    portal: "Organization", catalog: {}, scorecards: {}, scores: {},
    children: [{ key: "payments", report }],
  });

  const parent = together(child);
  assert.equal(parent.sources['child:["payments"]'].error, undefined);
  assert.deepEqual(parent.scorecards["@payments/ownership"].targetKinds, ["Library", "Service"]);
  assert.equal(parent.scorecards["@payments/readiness"].kind, "Service");
  assert.equal(parent.scores["@payments/ownership"]["@payments/library:client"].level, "gold");
  assert.deepEqual(parent.collections[0].members, ["@payments/service:payments", "@payments/library:client"]);
  assert.deepEqual(parent.collections[0].cardFacts, { "@payments/service:payments": ["region"] });

  child.scorecards.ownership.targetKinds = ["invalid kind"];
  assert.match(together(child).sources['child:["payments"]'].error, /could not be loaded/);
});

test("a child collection displays its own observations for a canonical asset", () => {
  const canonical = "service:root";
  const original = "service:payments";
  const report = aggregateReport({
    portal: "Organization",
    catalog: { Service: [canonical] },
    entityOverview: { [canonical]: { title: "Canonical service" } },
    entities: { [canonical]: { fields: { region: "us-east" } } },
    catalogAliases: [{ source: ["payments"], kind: "Service", from: original, to: canonical }],
    scorecards: {}, scores: {},
    children: [{ key: "payments", report: {
      portal: "Payments",
      catalog: { Service: [original] },
      entityOverview: { [original]: { title: "Payments observation" } },
      entities: { [original]: { fields: { region: "eu-west" } } },
      collections: [{
        name: "regional", title: "Regional services", kinds: ["Service"], columns: ["region"],
        members: [original], cardFacts: { [original]: ["region"] },
      }],
      scorecards: {}, scores: {},
    } }],
  });
  const [row] = collectionRows(report, report.collections[0]);
  assert.equal(row.id, canonical);
  assert.equal(row.href, "#entity/service%3Aroot");
  assert.equal(row.name, "Payments observation");
  assert.deepEqual(row.fields, { title: "Payments observation", region: "eu-west", owner: undefined });
});

test("practice summaries compare only identical publications and keep source-qualified decisions", async () => {
  const { practices, searchPractices } = await import("../src/lib/practices.ts");
  const { scopeReport } = await import("../src/lib/explore.ts");
  const child = (key, status, check = "entity.signed") => ({
    key, title: key, report: {
      portal: key, catalog: { Service: ["service:shared"] },
      entities: { "service:shared": { fields: { region: key } } },
      scorecards: { review: { title: "Review", kind: "Service", levels: ["ready"],
        rules: { verified: { level: "ready", check, basis: "measured" } } } },
      scores: { review: { "service:shared": status === "skipped" ? { level: "skipped" }
        : { level: "none", rules: { verified: status }, evidence: { verified: [key] } } } },
    },
  });
  const report = aggregateReport({ portal: "Root", catalog: {}, scorecards: {}, scores: {},
    children: [child("one", "pass"), child("two", "fail"), child("three", "unknown"),
      child("four", "skipped"), child("five", "pass", "entity.verified"), { key: "broken", error: "Unavailable" }],
  });
  const groups = practices(report);
  assert.equal(groups.length, 2);
  assert.deepEqual(groups[0].counts, { pass: 1, fail: 1, unknown: 1, skipped: 1 });
  assert.equal(new Set(groups[0].items.map(item => item.id)).size, 4);
  assert.deepEqual(groups[0].items.find(item => item.publisher === "two").evidence, ["two"]);
  assert.deepEqual(groups[1].counts, { pass: 1, fail: 0, unknown: 0, skipped: 0 });
  const narrowed = searchPractices(groups, " TWO ");
  assert.equal(narrowed.length, 1);
  assert.deepEqual(narrowed[0].counts, { pass: 0, fail: 1, unknown: 0, skipped: 0 });
  assert.equal(narrowed[0].publishers.size, 1);
  assert.equal(narrowed[0].items[0].publisher, "two");
  assert.deepEqual(searchPractices(groups, "review"), groups);
  assert.equal(searchPractices(groups, "missing source").length, 0);
  const scoped = practices(scopeReport(report, 'child:["two"]'));
  assert.equal(scoped.length, 1);
  assert.deepEqual(scoped[0].items.map(item => item.fields.region), ["two"]);
});

test("a directory separates record, result and publication counts without relying on repository names", async () => {
  const { directoryFirst, directory, facets, breakdown, paginate } = await import("../src/lib/federation-directory.ts");
  const source = (i, check = "entity.checked") => ({
    key: "line/"+i, title: "Line "+i, report: {
      portal: "Line "+i, catalog: { Batch: ["batch:a","batch:b"] },
      entities: { "batch:a":{fields:{ shift:"day" }}, "batch:b":{fields:i ? {shift:"night"} : {}} },
      scorecards: { inspection:{ title:"Inspect the seal", kind:"Batch", levels:["ready"],
        rules:{ seal:{level:"ready",check,basis:"measured"} } } },
      scores:{ inspection:{
        "batch:a": { level:"ready", rules:{seal:"pass"} },
        "batch:b": i ? {level:"none",rules:{seal:i === 1 ? "unknown" : "fail"}} : {level:"skipped"},
      } },
    },
  });
  const snapshot = children => aggregateReport({portal:"Factory",catalog:{},scorecards:{},scores:{},children});
  const four = Array.from({length:4},(_,i)=>source(i));
  assert.equal(directoryFirst(snapshot([...four,source(4,"different")])),false);
  const report = snapshot([...four,source(4),{key:"lost",error:"Unavailable"}]);
  assert.equal(directoryFirst(report),true);
  assert.equal(directoryFirst({...report,viewer:"operator"}),false);
  assert.equal(directoryFirst({...report,tracks:{plan:{}}}),false);
  const index = directory(report);
  assert.equal(index.inventory.length,1);
  assert.equal(index.subjects.size,10);
  assert.equal(index.sources.length,7);
  assert.equal(index.groups.length,1);
  const group = index.groups[0];
  assert.equal(group.publishers.size,5);
  assert.deepEqual(group.counts,{pass:5,fail:3,unknown:1,skipped:1});
  assert.deepEqual([...facets(group.items).get("shift")],["day","night"]);
  const buckets = breakdown(group.items,"shift");
  assert.deepEqual(buckets.map(b => [b.name,b.n]),[["day",5],["night",4],[undefined,1]]);
  assert.equal(buckets[2].counts.skipped,1);
  assert.equal(buckets[1].counts.unknown,1);
  assert.equal(index.cards.get(group.items[0].card).length,2);
  assert.equal(index.subjects.get(group.items[0].id).findings[0].group,group);
  const rows = Array.from({length:49},(_,i)=>i);
  assert.equal(paginate(rows,"-2").page,1);
  assert.deepEqual(paginate(rows,"99").rows,[48]);
});

test("rule evidence does not promote unrelated record citations or interpret complex expressions", async () => {
  const { initialGroup, directInput } = await import("../src/lib/federation-directory.ts");
  const item = { fields:{ verified:"unknown", citations:["https://example.org/elsewhere"] } };
  const group = check => ({ rule:{ check } });
  assert.deepEqual(directInput(group("entity.verified == 'pass'"), item), {field:"verified",value:"unknown"});
  for (const expr of ["entity.verified == 'pass' || true","entity.verified.size() > 0","entity.other == true",
    "entity.verified.child != 'no'", "entity.constructor == true", "entity.citations == 'pass'"]) {
    assert.equal(directInput(group(expr),item),undefined,expr);
  }
  const records = ["day","night","day","night"].map((shift,i) =>
    ({fields:{aTrace:i < 3 ? "path-"+i : "path-0",flag:i%2?"pass":"unknown",shift}}));
  assert.equal(initialGroup(records),"shift");
  assert.equal(initialGroup(records.slice(0,1)),undefined);
});

test("reference labels preserve the site and line without changing the target", async () => {
  const { reference } = await import("../src/lib/federation-directory.ts");
  const url = "https://docs.example.org/source/path/Makefile#L79";
  assert.deepEqual(reference(url),{url,label:"docs.example.org / Makefile#L79"});
  for (const value of ["https://", "hello https://example.com", "http://example.com", "https://user@example.org", "file:///tmp/a", "javascript:void(0)"]) {
    assert.equal(reference(value),undefined);
  }
});
