import assert from "node:assert/strict";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const vite = await createServer({ root, configFile: false, server: { middlewareMode: true, ws: false }, appType: "custom" });
after(() => vite.close());
const { brokenEntities, missingReferences } = await vite.ssrLoadModule("/npm/ui/src/catalog.ts");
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
