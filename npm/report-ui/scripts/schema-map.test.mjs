import assert from "node:assert/strict";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { schemaDeclarations, schemaPublications } = await import("../src/lib/schema-map.ts");

test("declarations keep direction and multiplicity and stay in one published model", () => {
  assert.deepEqual(schemaDeclarations({
    Service: { relations: { dependsOn: { to: "Service", many: true }, ownedBy: { to: "Team", many: false },
      hidden: { to: "Withheld", many: false } } },
    Disconnected: {},
    Team: {},
  }), [
    { from: "Service", relation: "dependsOn", to: "Service", many: true },
    { from: "Service", relation: "ownedBy", to: "Team", many: false },
  ]);
  assert.deepEqual(schemaDeclarations({ Legacy: {} }), []);
});

test("a bounded relation links each visible target kind in the published model", () => {
  assert.deepEqual(schemaDeclarations({
    Service: { relations: { dependsOn: { to: ["Service", "Library", "Withheld"], many: true } } },
    Library: {},
  }), [
    { from: "Service", relation: "dependsOn", to: "Library", many: true },
    { from: "Service", relation: "dependsOn", to: "Service", many: true },
  ]);
});

test("repository scope uses the nearest publication and local scope excludes children", () => {
  const data = {
    sources: {
      local: { title: "Local" },
      team: { title: "Team", parent: "local" },
      repository: { title: "Repo", parent: "team", repository: true },
    },
    sourceKinds: { local: {}, team: {} },
  };
  assert.deepEqual(schemaPublications(data, "local"), ["local"]);
  assert.deepEqual(schemaPublications(data, "repository"), ["team"]);
  assert.deepEqual(schemaPublications(data), ["local", "team"]);
});
