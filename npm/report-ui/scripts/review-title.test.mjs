import assert from "node:assert/strict";
import { register } from "node:module";
import test from "node:test";

register("./ts-resolve.mjs", import.meta.url);
const { relationshipPeerName } = await import("../src/lib/entity-relations.ts");

const data = {
  entities: {
    "assessment:crate-design/crate:api": { fields: { rubric: "crate-design", entity: "crate:api" } },
    "finding:crate-design/crate:api#small-contract": { fields: { rubric: "crate-design", subject: "crate:api", criterion: "small-contract" } },
    "assessment:empty": { fields: { rubric: "", entity: "crate:api" } },
    "crate:api": { fields: {} },
    "crate:web": { fields: {} },
  },
  entityOverview: { "crate:web": { title: "Web shop" } },
};

test("a review is named after what it judged, and other items without their kind", () => {
  const name = id => relationshipPeerName(data, id);
  assert.equal(name("assessment:crate-design/crate:api"), "Crate design of api");
  assert.equal(name("finding:crate-design/crate:api#small-contract"), "Crate design of api: small contract");
  assert.equal(name("assessment:empty"), "empty");
  assert.equal(name("crate:api"), "api");
  assert.equal(name("crate:web"), "Web shop");
  assert.equal(name("plain"), "plain");
});

test("either approver is named with or", async () => {
  const { anyOf } = await import("../../ui-kit/src/entity.ts");
  const names = { "user:bob": "Bob", "group:platform": "Platform" };
  assert.equal(anyOf("bob|group:platform", id => names[id]), "Bob or Platform");
  assert.equal(anyOf("user:bob|bob", id => names[id]), "Bob");
});
