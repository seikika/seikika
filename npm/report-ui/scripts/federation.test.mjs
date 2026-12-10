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
