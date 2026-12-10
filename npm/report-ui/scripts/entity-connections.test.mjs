import assert from "node:assert/strict";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { entityConnections, entityMapHref } = await import("../src/lib/entity-connections.ts");
const { aggregateReport } = await import("../src/lib/federation.ts");
const { withMetaCatalog } = await import("../src/lib/meta-catalog.ts");
const kinds = { app: "Service", owner: "Team" };
const report = { portal: "Fixture", catalog: { Service: ["app"], Team: ["owner"] }, scorecards: {}, scores: {},
  entities: { app: { fields: {}, relations: { in: [], out: [{ relation: "ownedBy", to: "owner" }] } } } };

test("relationships with absent observations stay unavailable through federation", () => {
  const legacy = { ...report, entities: { app: { fields: {} } }, children: [{ key: "edge", report }] };
  assert.equal(entityConnections(aggregateReport(legacy), "app", kinds).published, false);
  const empty = { ...report, entities: { app: { fields: {}, relations: { in: [], out: [] } } } };
  assert.deepEqual(entityConnections(withMetaCatalog(empty), "app", kinds).edges, []);
  assert.equal(entityConnections(withMetaCatalog(empty), "app", kinds).published, true);
});

test("a source scope preserves per-publication labels and excludes missing and hidden peers", () => {
  const sources = { local: { local: true, title: "Home" }, child: { parent: "local", title: "Child" } };
  const sourceKinds = {
    local: { Service: { display: { relations: { ownedBy: false } } } },
    child: { Service: { display: { relations: { ownedBy: "Maintainer" } } } },
  };
  const entitySources = { app: { source: "local", original: "app" }, owner: { source: "child", original: "owner" } };
  const entityObservations = { app: [{ source: "child", original: "child-app", detail: { fields: {}, relations: {
    in: [], out: [{ relation: "ownedBy", to: "owner" }, { relation: "uses", to: "unlisted" }],
  } } }] };
  const data = { ...withMetaCatalog(report), sources, sourceKinds, entitySources, entityObservations };
  assert.deepEqual(entityConnections(data, "app", kinds, "local").edges, []);
  const [edge] = entityConnections(data, "app", kinds, "child").edges;
  assert.equal(edge.label, "Maintainer");
  assert.equal(edge.relation, "ownedBy");
  assert.equal(edge.peer, "owner");
  assert.equal(edge.direction, "outgoing");
  assert.equal(edge.source, "Child-defined · Child");
  assert.equal(entityConnections(data, "app", kinds).edges.length, 1);
  assert.equal(entityMapHref("app:a/b", "child"), "#entity/app%3Aa%2Fb?view=map&scope=child");
});

test("parallel relations survive while a self loop reported in both directions is counted once", () => {
  const data = { ...report, entities: { app: { fields: {}, relations: {
    in: [{ relation: "dependsOn", from: "app" }, { relation: "maintains", from: "owner" }],
    out: [{ relation: "dependsOn", to: "app" }, { relation: "ownedBy", to: "owner" }],
  } } } };
  assert.deepEqual(entityConnections(data, "app", kinds).edges.map(row => [row.relation, row.direction]), [
    ["dependsOn", "outgoing"], ["maintains", "incoming"], ["ownedBy", "outgoing"],
  ]);
});

test("incoming peers of different kinds keep their own labels and shared predicate", () => {
  const data = {
    ...report,
    kinds: {
      Service: { display: { relations: { supports: "Service support" } } },
      Team: { display: { relations: { supports: "Team support" } } },
    },
    entities: { target: { fields: {}, relations: {
      in: [{ relation: "supports", from: "app" }, { relation: "supports", from: "owner" }], out: [],
    } } },
  };
  const edges = entityConnections(data, "target", { ...kinds, target: "Resource" }).edges;
  assert.deepEqual(edges.map(edge => [edge.peer, edge.relation, edge.label]), [
    ["app", "supports", "Service support · Service"],
    ["owner", "supports", "Team support · Team"],
  ]);
});
