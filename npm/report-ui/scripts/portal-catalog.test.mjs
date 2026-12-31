import assert from "node:assert/strict";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const vite = await createServer({ root, configFile: false, server: { middlewareMode: true, ws: false }, appType: "custom" });
after(() => vite.close());
const { brokenEntities, findActions, missingReferences } = await vite.ssrLoadModule("/npm/ui/src/catalog.ts");
const data = {
  portal: "Acme", scorecards: {}, scores: {},
  catalog: { Group: ["group:payments"], Component: ["component:old", "component:fine"] },
  kinds: { Component: { fields: { dependsOn: { type: "ref" }, note: { type: "string" } } } },
  views: { "component:old": { owner: { owner: "group:gone", source: "owner" } }, "component:fine": { owner: { owner: "group:payments", source: "owner" } } },
  entities: {
    "component:old": { fields: { title: "Old importer", owner: "group:gone", dependsOn: "resource:mainframe", note: "see:this" } },
    "component:fine": { fields: { owner: "group:payments", dependsOn: "component:old" } },
  },
};

test("a missing owner and a missing dependency are both found, for one entity and for all", () => {
  const missing = [{ id: "group:gone", label: "Owner" }, { id: "resource:mainframe", label: "Depends on" }];
  assert.deepEqual(missingReferences(data, "component:old"), missing);
  assert.deepEqual(brokenEntities(data), [{ id: "component:old", title: "Old importer", missing }]);
});

test("a catalog that spans portals is not called broken for what another portal holds", () => {
  assert.deepEqual(brokenEntities({ ...data, sources: { local: {} } }), []);
});

test("asking for something new finds the action that makes it", () => {
  const actions = [
    { name: "create-service", kind: "Template", entities: ["template:service"], executor: "connector", catalogId: "action:create-service", description: "A repository with CI." },
    { name: "rotate-key", kind: "Component", entities: ["component:fine"], executor: "connector" },
  ];
  const found = query => findActions({ ...data, actions }, query).map(({ title, href, wished }) => [title, href, wished]);
  const service = [["Create service", "#action/action%3Acreate-service", true]];
  for (const query of ["create a new service", "new service", "How do I create a service", "create-service"]) assert.deepEqual(found(query), service, query);
  // A plain name is more likely to be an entity's, so the action stands after those.
  assert.deepEqual(found("service"), [["Create service", "#action/action%3Acreate-service", false]]);
  assert.deepEqual(found("rotate key"), [["Rotate key", "#actions", false]]);
  for (const query of ["", "a", "payments service", "new team"]) assert.deepEqual(found(query), [], query);
});
