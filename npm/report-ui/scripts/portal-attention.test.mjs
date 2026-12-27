import assert from "node:assert/strict";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const vite = await createServer({ root, configFile: false, server: { middlewareMode: true, ws: false }, appType: "custom" });
after(() => vite.close());
const { fromCatalog, fromInbox, fromStandards, inOrder, runTitle, subjectOf, lifecycleSummary, listed, wholeInbox } = await vite.ssrLoadModule("/npm/ui/src/attention.ts");
const component = (title, lifecycle, dependsOn = []) => ({ fields: { title, lifecycle, dependsOn } });
const data = {
  portal: "Acme", scorecards: {}, scores: {},
  catalog: { Group: ["group:payments"], Component: ["component:shop", "component:old", "component:pdf", "component:theirs", "component:lost"], Template: ["template:service"] },
  kinds: { Component: { fields: { dependsOn: { type: "ref" } } } },
  entities: {
    "component:shop": component("Shop", "production", ["component:theirs", "component:old"]),
    "component:old": component("Old", "deprecated"),
    "component:pdf": component("Pdf", "Retired"),
    "component:theirs": component("Theirs", "deprecated"),
    "component:lost": component("Lost", "experimental", ["component:gone"]),
    "template:service": { fields: { title: "Service template" } },
  },
};
const portal = { type: "portal" };
const notice = (id, more) => ({ id, entity: "template:service", read: false, source: portal, run: "run_" + id, ...more });

test("broken references come first, then what is still used, then what can go", () => {
  const found = fromCatalog(data, ["component:pdf", "component:old", "component:shop", "component:lost"]);
  assert.deepEqual(found.map(item => [item.label, item.tag]), [
    ["Lost", "Not in the catalog"], ["Old", "Deprecated"], ["Shop", "Uses deprecated"], ["Pdf", "Retired"],
  ]);
  assert.match(found[0].detail, /component:gone/);
  assert.equal(found[1].detail, "Still used by Shop.");
  // Old belongs to the same team and has its own line.
  assert.equal(found[2].detail, "It uses Theirs, which is on the way out.");
});

test("a team whose things are all in order has nothing listed", () => {
  assert.deepEqual(fromCatalog({ ...data, entities: { ...data.entities, "component:shop": component("Shop", "production") } }, ["component:shop"]), []);
  assert.deepEqual(fromCatalog(data, []), []);
});

test("failing rules are one line, and none when every rule passes", () => {
  const owned = [{ id: "component:shop", failing: ["ready:runbook"] }, { id: "component:old", failing: [] }];
  const [line] = fromStandards(data, owned);
  assert.equal(line.label, "1 of 2 entities your teams own by name fails a rule");
  assert.match(line.detail, /^The table below /);
  assert.deepEqual(fromStandards(data, owned.slice(1)), []);
});

test("what was checked and found in order is said, and only that", () => {
  const entity = (id, more) => ({ id, failing: [], levels: {}, ...more });
  assert.deepEqual(inOrder(data, []), []);
  assert.deepEqual(inOrder(data, [entity("component:pdf")]), ["everything your teams refer to is in the catalog"]);
  assert.deepEqual(inOrder(data, [entity("component:lost")]), ["nothing they depend on is deprecated"]);
  assert.deepEqual(inOrder(data, [entity("component:shop", { levels: { ready: "gold" } })]), ["everything your teams refer to is in the catalog", "every rule passes"]);
  assert.deepEqual(inOrder(data, [entity("component:shop", { levels: { ready: "none" }, failing: ["ready:runbook"] })]), ["everything your teams refer to is in the catalog"]);
});

test("a request is told apart by the first thing its form asks for", () => {
  const actions = [{ name: "create-service", inputs: { required: ["name"], properties: { about: { type: "string" }, name: { type: "string" }, owner: { type: "string" } } } }];
  assert.equal(subjectOf({ ...data, actions }, "create-service", { about: "Sells cards.", name: "gift-cards" }), "gift-cards");
  assert.equal(subjectOf({ ...data, actions }, "create-service", { owner: "x" }), undefined);
  assert.equal(subjectOf(data, "create-service", undefined), undefined);
});

test("an approval stays until it is given, and comes before everything else", () => {
  const found = fromInbox(data, [
    notice("bad", { title: "create-service on template:service failed", event: "run-finished", state: "failed", body: "No access." }),
    notice("ask", { title: "create-service on template:service needs your approval", event: "approval", read: true }),
  ], [{ id: "run_ask", action: "create-service", entity: "template:service", state: "awaiting_approval", requested_by: "user:ann" }]);
  assert.deepEqual(found.map(item => item.label), ["Create service on Service template", "Create service on Service template"]);
  assert.equal(found[0].tag, "Approve");
  assert.match(found[0].href, /run=run_ask/);
  assert.match(found[0].detail, /^ann asked for this/);
  assert.equal(found[1].detail, "Your request failed. No access.");
});

test("good news, read news, muted senders and announcements ask for nothing", () => {
  const pager = { type: "connector", name: "pager" };
  const found = fromInbox(data, [
    notice("good", { title: "create-service on template:service succeeded", event: "run-finished", state: "succeeded" }),
    notice("seen", { title: "create-service on template:service failed", event: "run-finished", state: "failed", read: true }),
    { id: "muted", entity: "component:shop", title: "Down", read: false, muted: true, severity: "critical", source: pager },
    { id: "calm", entity: "component:shop", title: "Fine", read: false, severity: "normal", source: pager },
    { id: "news", entity: "portal:acme", title: "Outage on Sunday", read: false, source: portal, announcement: "a" },
    { id: "page", entity: "component:shop", title: "Down", read: false, severity: "critical", source: pager },
  ]);
  assert.deepEqual(found.map(item => [item.key, item.detail]), [["page", "Sent by pager about Shop."]]);
});

test("an older request is found behind a page of newer messages, and what was not read is said", async () => {
  const pages = (count) => async (path) => {
    const page = Number(new URLSearchParams(path.split("?")[1]).get("before") ?? count);
    return { status: 200, etag: "a", snapshot: "1", body: { notifications: [notice("page" + page, { title: "x" })], next: page > 1 ? page - 1 : null } };
  };
  const whole = await wholeInbox(pages(3), "/v1/notifications?limit=1");
  assert.deepEqual(whole.body.notifications.map(item => item.id), [notice("page3", {}).id, notice("page2", {}).id, notice("page1", {}).id]);
  assert.equal(whole.body.next, null);
  assert.equal(whole.etag, undefined, "a tag of the first page would hide a change in a later one");
  const long = await wholeInbox(pages(40), "/v1/notifications?limit=1");
  assert.equal(long.body.notifications.length, 5);
  assert.notEqual(long.body.next, null);
  const broken = await wholeInbox(async path => path.includes("before") ? { status: 503, body: null } : pages(3)(path), "/v1/notifications?limit=1");
  assert.equal(broken.status, 503);
});

test("an action on the template named after it is said once", () => {
  assert.equal(runTitle({ ...data, entities: { "template:service": { fields: { title: "create-service" } } } }, "create-service", "template:service"), "Create service");
  assert.equal(runTitle(data, "restart", "component:shop"), "Restart on Shop");
});

test("names and lifecycles read as a person would say them", () => {
  assert.equal(listed(["A"]), "A");
  assert.equal(listed(["A", "B", "C", "D"]), "A, B, C and D");
  assert.equal(listed(["A", "B", "C", "D", "E"]), "A, B, C and 2 more");
  assert.equal(lifecycleSummary(data, ["component:old", "component:theirs", "component:shop", "template:service"]), "2 deprecated, 1 production, 1 without a lifecycle");
});

test("part of a name finds the thing before the files below its folder", async () => {
  const { findEntities } = await import("../../ui/src/catalog.ts");
  const files = ["crates/shop-authz/src/lib.rs", "crates/shop-authz/README.md"];
  const report = { catalog: { File: files.map(path => "file:" + path), Crate: ["crate:shop-api", "crate:shop-authz"] }, kinds: {}, scorecards: {} };
  const found = findEntities(report, "authz", 10).map(match => match.title);
  assert.deepEqual(found, ["shop-authz", "crates/shop-authz/README.md", "crates/shop-authz/src/lib.rs"]);
  assert.deepEqual(findEntities(report, "lib", 10).map(match => match.title), ["crates/shop-authz/src/lib.rs"]);
});

test("a short list of suggestions starts with the software and keeps the team of the same name", async () => {
  const { findEntities } = await import("../../ui/src/catalog.ts");
  const names = { Component: ["api", "sdk", "worker", "gateway"], Resource: ["db"], Group: [""], System: [""] };
  const catalog = Object.fromEntries(Object.entries(names).map(([kind, all]) => [kind, all.map(name => kind.toLowerCase() + ":payments" + (name && "-" + name))]));
  const entities = Object.fromEntries(Object.values(catalog).flat().map(id => [id, { fields: { title: id.split(":")[1].replace("-", " ") } }]));
  const found = findEntities({ catalog, entities, kinds: {}, scorecards: {} }, "payment", 6);
  assert.deepEqual(found.map(match => match.id), ["component:payments-api", "component:payments-sdk", "component:payments-worker", "group:payments", "system:payments", "resource:payments-db"]);
  assert.equal(findEntities({ catalog: { Component: catalog.Component }, entities, kinds: {}, scorecards: {} }, "payment", 4).length, 4, "other kinds are not needed to fill the list");
});
