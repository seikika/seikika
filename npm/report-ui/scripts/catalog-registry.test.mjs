import test from "node:test";
import assert from "node:assert/strict";
import { createCatalogRegistry } from "../src/extensions/registry.ts";

const field = (id, kind, field) => ({ apiVersion: 1, target: "field", id, kind, field, mount() {} });

test("ID and selector conflicts disable both claimants in either order and leave other targets intact", () => {
  const ok = field("acme/ok", "Repository", "constructor");
  const entries = [
    ok, field("acme/one", "A", "a"), field("acme/two", "A", "a"),
    field("acme/two", "B", "b"), field("acme/three", "C", "c"),
    { ...field("acme/three", "C", "c"), apiVersion: 2 },
  ];
  for (const candidates of [entries, entries.toReversed()]) {
    const registry = createCatalogRegistry(candidates);
    assert.equal(registry.field("Repository", "constructor").id, ok.id);
    assert.equal(registry.field("repository", "constructor"), undefined);
    assert.equal(registry.field("A", "a"), undefined);
    assert.equal(registry.field("B", "b"), undefined);
    assert.equal(registry.field("C", "c").id, "acme/three");
    assert.equal(registry.layout("Repository"), undefined);
  }
});

test("empty, invalid and independently configured apps retain separate registries", () => {
  for (const input of [null, {}, 17, [null, {}, { ...field("acme/x", "X", "y"), mount: "x" }]]) {
    assert.equal(createCatalogRegistry(input).field("X", "y"), undefined);
  }
  const accepted = field("acme/field", "X", "y");
  const registry = createCatalogRegistry([accepted]);
  assert.equal(createCatalogRegistry([]).field("X", "y"), undefined);
  assert.equal(registry.field("X", "y").id, accepted.id);
});

test("faulty declarations cannot prevent other widgets mounting or change a resolved selector", () => {
  const entry = field("acme/good", "Repository", "stage");
  entry.mount = function () { assert.equal(this, entry); };
  const broken = { get id() { throw new Error("unavailable during initialization"); } };
  const registry = createCatalogRegistry([broken, entry]);
  entry.field = "other";
  entry.mount = () => assert.fail("mount changed after registration");
  const resolved = registry.field("Repository", "stage");
  assert.equal(resolved.field, "stage");
  resolved.mount();
  assert.equal(registry.field("Repository", "other"), undefined);
});

const block = (id, extra = {}) => ({ apiVersion: 2, target: "block", id, mount() {}, ...extra });
const page = (id, kind) => ({ apiVersion: 2, target: "page", id, kind, mount() {} });

test("version 2 blocks are found by id, limited to their kind, and keep valid requires only", () => {
  const registry = createCatalogRegistry([
    block("acme/any"), block("acme/crate-only", { kind: "Crate" }),
    block("acme/needs", { requires: ["fields.functions"] }),
    block("acme/bad-requires", { requires: ["functions"] }),
    block("acme/bad-kind", { kind: "" }),
    block("acme/nested-requires", { requires: ["fields.a.b"] }),
    // A field extension on a kind named "block" never meets a block of the same id.
    field("acme/clash", "block", "acme/any"),
  ]);
  assert.equal(registry.block("acme/any", "Crate").id, "acme/any");
  assert.equal(registry.block("acme/any", "Service").id, "acme/any");
  assert.equal(registry.block("acme/crate-only", "Crate").id, "acme/crate-only");
  assert.equal(registry.block("acme/crate-only", "Service"), undefined);
  assert.deepEqual(registry.block("acme/needs", "Crate").requires, ["fields.functions"]);
  assert.equal(registry.block("acme/bad-requires", "Crate"), undefined);
  assert.equal(registry.block("acme/bad-kind", "Crate"), undefined);
  assert.equal(registry.block("acme/nested-requires", "Crate"), undefined, "requires names a top-level field");
  assert.equal(registry.field("block", "acme/any").id, "acme/clash");
});

test("a page and a v1 layout for the same kind conflict, and each lookup returns only its own target", () => {
  const alone = createCatalogRegistry([page("acme/crate-page", "Crate"), field("acme/f", "Crate", "x")]);
  assert.equal(alone.page("Crate").id, "acme/crate-page");
  assert.equal(alone.layout("Crate"), undefined);
  const layout = { apiVersion: 1, target: "layout", id: "acme/crate-layout", kind: "Crate", mount() {} };
  const both = createCatalogRegistry([page("acme/crate-page", "Crate"), layout]);
  assert.equal(both.page("Crate"), undefined);
  assert.equal(both.layout("Crate"), undefined);
  assert.equal(createCatalogRegistry([layout]).page("Crate"), undefined);
});

test("a page of the portal's own is found by its id, apart from blocks and entity pages of that name", () => {
  const own = id => ({ apiVersion: 2, target: "portal-page", id, mount() {} });
  const registry = createCatalogRegistry([own("acme/costs"), page("acme/other", "acme/costs"), block("acme/trend"), { ...own("acme/old"), apiVersion: 1 }]);
  assert.equal(registry.portalPage("acme/costs").id, "acme/costs");
  for (const id of ["acme/other", "acme/trend", "acme/old"]) assert.equal(registry.portalPage(id), undefined);
});
