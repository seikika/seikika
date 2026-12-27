import assert from "node:assert/strict";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const vite = await createServer({ root, configFile: false, server: { middlewareMode: true, ws: false }, appType: "custom" });
after(() => vite.close());
const { collect, fieldsFor, holds, problems, sectionsFor, titles } = await vite.ssrLoadModule("/npm/report-ui/src/lib/action-form.ts");
const { entitySuggestions, entityTyped } = await vite.ssrLoadModule("/npm/report-ui/src/lib/entity-suggestions.ts");
const { aggregateReport } = await vite.ssrLoadModule("/npm/report-ui/src/lib/federation.ts");

const text = { type: "string" };
const inputs = {
  type: "object", required: ["name", "provider"],
  properties: {
    notes: { type: "string", "x-seikika-widget": "textarea" },
    provider: { type: "string", enum: ["aws", "gcp"], enumNames: ["Amazon", "Google"], default: "aws" },
    name: { type: "string", pattern: "^[a-z-]+$", minLength: 3 },
  },
  allOf: [
    // Listed first on purpose: it depends on a default of the next one.
    { if: { properties: { region: { const: "us" } }, required: ["region"] }, then: { properties: { zone: { ...text, default: "a" } } } },
    { if: { properties: { provider: { const: "aws" } }, required: ["provider"] },
      then: { properties: { region: { ...text, enum: ["us", "eu"], default: "us" }, account: { ...text, title: "AWS account", pattern: "^[0-9]+$" } }, required: ["account"] },
      else: { properties: { region: { ...text, enum: ["europe-west1"] } } } },
  ],
};
/** Enter values by input name, as the form does by the key of the field it shows. */
function enter(schema, entered, values) {
  for (const [name, value] of Object.entries(values)) entered = { ...entered, [fieldsFor(schema, entered).find(field => field.name === name).key]: value };
  return entered;
}
const names = fields => fields.map(field => field.name);
const one = (input, value, required = false) => {
  const schema = { properties: { it: input }, required: required ? ["it"] : [] };
  const entered = value === undefined ? {} : { it: value };
  const fields = fieldsFor(schema, entered);
  const said = Object.values(problems(fields, entered));
  return said.length ? said.join(" ") : { ...collect(fields, entered) }.it;
};

test("a condition is decided as JSON Schema decides it", () => {
  const cases = [
    [{ properties: { a: { const: "x" } } }, { a: "x" }, true],
    [{ properties: { a: { const: "x" } } }, { a: "y" }, false],
    [{ properties: { a: { const: "x" } } }, {}, true], // a missing input passes a comparison
    [{ properties: { a: { const: "x" } }, required: ["a"] }, {}, false],
    [{ properties: { a: { const: false } } }, { a: false }, true],
    [{ properties: { a: { const: 1 } } }, { a: "1" }, false],
    [{ properties: { a: { enum: ["x", "y"] } } }, { a: "y" }, true],
    [{ properties: { a: { not: { const: "x" } } } }, { a: "x" }, false],
    [{ properties: { a: { not: { enum: ["x", "y"] } } } }, { a: "z" }, true],
    [{ allOf: [{ required: ["a"] }, { required: ["b"] }] }, { a: 1 }, false],
    [{ anyOf: [{ required: ["a"] }, { required: ["b"] }] }, { a: 1 }, true],
    [{ anyOf: [{ required: ["a"] }, { required: ["b"] }] }, {}, false],
    [{ not: { properties: { a: { const: "x" } } } }, {}, false],
    [{ not: { required: ["a"] } }, {}, true],
    [{ properties: { a: { const: ["x"] } } }, { a: ["x"] }, true],
  ];
  for (const [condition, values, wanted] of cases) assert.equal(holds(condition, values), wanted, JSON.stringify([condition, values]));
});

test("conditional fields follow the input that decides, with defaults that lead to other fields", () => {
  const fields = fieldsFor(inputs, {});
  assert.deepEqual(names(fields), ["name", "provider", "account", "region", "zone", "notes"]);
  assert.deepEqual({ ...collect(fields, {}) }, { provider: "aws", region: "us", zone: "a" });
  assert.deepEqual(fields.filter(field => field.required).map(field => field.name), ["name", "provider", "account"]);
});

test("a hidden field is not sent, and its value comes back with it", () => {
  const typed = enter(inputs, {}, { name: "shop", account: "123", region: "eu" });
  const google = enter(inputs, typed, { provider: "gcp" });
  assert.deepEqual(names(fieldsFor(inputs, google)), ["name", "provider", "region", "notes"]);
  assert.deepEqual({ ...collect(fieldsFor(inputs, google), google) }, { name: "shop", provider: "gcp" }, "a region of the other provider is not carried over");
  assert.deepEqual(problems(fieldsFor(inputs, google), google), {});
  const back = enter(inputs, google, { provider: "aws" });
  assert.deepEqual({ ...collect(fieldsFor(inputs, back), back) }, { name: "shop", provider: "aws", region: "eu", account: "123" });
});

test("a field left empty decides with the default the server fills in", () => {
  const cleared = enter(inputs, {}, { provider: "" });
  assert.ok(names(fieldsFor(inputs, cleared)).includes("account"));
});

test("problems cover the fields that apply", () => {
  const said = entered => Object.values(problems(fieldsFor(inputs, entered), entered));
  assert.deepEqual(said({}), ["Enter a value for name.", "Enter a value for AWS account."]);
  const wrong = enter(inputs, {}, { name: "My Shop", account: "abc" });
  assert.deepEqual(said(wrong), ["“My Shop” does not work as the name. Try “my-shop”.",
    "“abc” does not work as the AWS account. Check it for spaces, capitals and special characters."]);
  assert.deepEqual(said(enter(inputs, {}, { name: "ab", provider: "gcp" })), ["name needs at least 3 characters. This has 2."]);
});

test("a branch that says more about a top-level field wins", () => {
  const schema = { properties: { tier: { ...text, enum: ["gold", "free"] }, size: { ...text, title: "Size", enum: ["s", "m", "l"] } },
    allOf: [{ if: { properties: { tier: { const: "free" } }, required: ["tier"] }, then: { properties: { size: { ...text, enum: ["s"] } } } }] };
  const large = { size: "l", tier: "free" };
  const fields = fieldsFor(schema, large);
  assert.deepEqual(fields.find(field => field.name === "size").options, [{ value: "s", label: "s" }]);
  assert.deepEqual(problems(fields, large), { size: "Choose an allowed value for Size." });
});

test("what one input decides stays together, in the order of the conditions", () => {
  const when = (name, value, ...fields) => ({ if: { properties: { [name]: { const: value } }, required: [name] },
    then: { properties: Object.fromEntries(fields.map(field => [field, text])) } });
  const schema = { properties: { a: { ...text, default: "x" }, z: text }, allOf: [when("a", "x", "b"), when("a", "x", "c"), when("b", "y", "b2"), when("a", "x", "d")] };
  assert.deepEqual(names(fieldsFor(schema, enter(schema, {}, { b: "y" }))), ["a", "b", "b2", "c", "d", "z"]);
});

test("conditions that contradict each other still end", () => {
  fieldsFor({ allOf: [{ if: { not: { required: ["b"] } }, then: { properties: { b: { ...text, default: "x" } } } }] }, {});
});

test("sections group and order the fields, and an empty one is left out", () => {
  const schema = { ...inputs, "x-seikika-sections": [
    { title: "Hosting", inputs: ["region", "provider"] }, { title: "Placement", inputs: ["zone"] }, { title: "Basics", inputs: ["name"] }] };
  const shown = entered => sectionsFor(schema, fieldsFor(schema, entered)).map(section => [section.title, names(section.fields)]);
  assert.deepEqual(shown({}), [["Hosting", ["region", "provider"]], ["Placement", ["zone"]], ["Basics", ["name"]], [undefined, ["account", "notes"]]]);
  assert.deepEqual(shown({ provider: "gcp" }).map(([title]) => title), ["Hosting", "Basics", undefined]);
  assert.equal(sectionsFor(inputs, fieldsFor(inputs, {})).length, 1);
});

test("labels are shown and values are sent with their type", () => {
  assert.deepEqual(fieldsFor(inputs, {})[1].options, [{ value: "aws", label: "Amazon" }, { value: "gcp", label: "Google" }]);
  assert.equal(one({ type: "integer", enum: [1, 2], enumNames: ["One", "Two"] }, "2"), 2);
  assert.equal(one({ type: "boolean", enum: [true, false], enumNames: ["Public", "Private"] }, "false"), false);
  assert.equal(one({ ...text }), undefined);
  assert.equal(one({ type: "boolean" }, undefined, true), false);
  assert.equal(one({ type: "integer" }, "1.5"), "Enter a whole number.");
  assert.equal(one({ type: "integer", maximum: 3, title: "Replicas" }, "4"), "Replicas must be at most 3.");
});

test("options computed for the target win over the schema's own", () => {
  const [field] = fieldsFor({ properties: { app: { ...text, enum: ["a"], enumNames: ["A"] } } }, {}, { app: ["b"] });
  assert.deepEqual(field.options, [{ value: "b", label: "b" }]);
});

test("a list is a group of choices, lines of text or JSON", () => {
  const sizes = { type: "array", title: "Sizes", items: { type: "integer", enum: [1, 2, 3] } };
  assert.deepEqual(one(sizes, ["3", "1"]), [1, 3]);
  assert.equal(one(sizes), undefined);
  assert.deepEqual(one({ ...sizes, default: [2] }, []), [], "without it the server would fill the default in again");
  assert.equal(one({ ...sizes, minItems: 2 }, ["1"]), "Choose at least 2 for Sizes.");
  const tags = { type: "array", title: "Tags", uniqueItems: true, maxItems: 2, items: { ...text, pattern: "^[a-z]+$" } };
  assert.deepEqual(one(tags, " a \n\nb\r\n"), ["a", "b"]);
  assert.equal(one(tags, "  \n", true), "Enter a value for Tags.");
  assert.equal(one(tags, "a\na"), "“a” is there twice.");
  assert.equal(one(tags, "a\nb\nc"), "Enter at most 2 for Tags.");
  assert.match(one(tags, "a\nB!"), /“B!” does not work as the tags/);
  assert.deepEqual(one({ ...tags, default: ["x", "y"] }), ["x", "y"]);
  assert.deepEqual(one({ type: "array", items: { type: "number" } }, "[1.5]"), [1.5]);
  assert.equal(one({ type: "array", title: "N", items: { type: "number" } }, "[1.5"), "Enter valid JSON for N.");
});

test("a nested object is a group of fields", () => {
  const repo = { type: "object", required: ["name"], properties: { private: { type: "boolean", default: true }, name: { ...text, title: "Name" }, branch: text } };
  const at = name => fieldsFor({ properties: { it: repo } }, {})[0].fields.find(field => field.name === name).key;
  const send = (schema, entered, required = false) => {
    const fields = fieldsFor({ properties: { it: schema }, required: required ? ["it"] : [] }, entered);
    return [JSON.parse(JSON.stringify(collect(fields, entered))), Object.values(problems(fields, entered))];
  };
  assert.deepEqual(names(fieldsFor({ properties: { it: repo } }, {})[0].fields), ["name", "private", "branch"]);
  assert.deepEqual(send(repo, {}), [{}, []], "an optional group that nobody touched asks for nothing");
  assert.deepEqual(send(repo, {}, true)[1], ["Enter a value for Name."]);
  assert.deepEqual(send(repo, { [at("branch")]: "main" })[1], ["Enter a value for Name."]);
  assert.deepEqual(send(repo, { [at("name")]: "shop" }), [{ it: { name: "shop", private: true } }, []]);
  assert.deepEqual(send({ ...repo, default: { name: "web", private: false } }, {}), [{ it: { name: "web", private: false } }, []]);
  assert.deepEqual(one({ type: "object" }, '{"a":1}'), { a: 1 }, "an object without declared fields stays JSON");
});

test("a request is described with the titles of its own fields", () => {
  assert.deepEqual(titles(inputs, { provider: "aws", account: "1" }).account, "AWS account");
  assert.equal(titles(inputs, { provider: "gcp" }).account, undefined);
});

const catalog = {
  portal: "Acme", scorecards: {}, scores: {}, catalog: { Group: ["group:payments", "group:platform", "group:pay"], User: ["user:ann"] },
  entityOverview: { "group:payments": { title: "Payments" }, "group:platform": { title: "Developer platform" }, "user:ann": { title: "Ann Payne" } },
};
test("suggestions come from the catalog of the page, by name or id", () => {
  const ids = (...args) => entitySuggestions(catalog, ...args).map(item => item.id);
  assert.deepEqual(entitySuggestions(catalog, ["Group"], "dev"), [{ id: "group:platform", label: "Developer platform" }]);
  assert.deepEqual(ids(["Group", "User"], "pay"), ["group:payments", "user:ann", "group:pay"]);
  assert.deepEqual(ids(["Group"], "group:pay"), ["group:pay", "group:payments"], "an exact id comes first");
  assert.deepEqual(ids(["Group"], "group:hidden"), []);
  assert.deepEqual(ids(["Missing"], ""), []);
  assert.equal(entitySuggestions(catalog, ["Group"], "", "local", 2).length, 2);
});

test("a typed name that only one entity has becomes that entity", () => {
  const typed = (kinds, text) => entityTyped(entitySuggestions(catalog, kinds, text), text);
  for (const text of ["developer platform", " Platform ", "GROUP:platform"]) assert.equal(typed(["Group"], text), "group:platform", text);
  assert.equal(typed(["Group"], "group:pay"), "group:pay");
  assert.equal(typed(["Group"], "plat"), "plat", "a part of a name is no choice");
  assert.equal(typed(["Group"], ""), "");
  const twins = [{ id: "group:a/web", label: "Web" }, { id: "group:b/web", label: "Web" }];
  assert.equal(entityTyped(twins, "web"), "web", "two entities have this name");
});

test("an action of another portal is offered that portal's entities by its own ids", () => {
  const data = { ...catalog, catalog: { Group: ["group:payments", "child/group:web"] },
    entitySources: { "group:payments": { source: "local", original: "group:payments" }, "child/group:web": { source: "child:web", original: "group:web" } } };
  assert.deepEqual(entitySuggestions(data, ["Group"], "", "child:web").map(item => item.id), ["group:web"]);
  assert.deepEqual(entitySuggestions(data, ["Group"], "").map(item => item.id), ["group:payments"]);
});

test("a published action keeps its conditions, and a malformed one is not trusted", () => {
  const child = actionInputs => ({ ...catalog, actions: [{ name: "create", kind: "Group", entities: [], executor: "command", inputs: actionInputs }] });
  const received = actionInputs => {
    const data = aggregateReport({ ...catalog, children: [{ key: "web", title: "Web", report: child(actionInputs) }] });
    return data.actions.find(action => action.name === "create")?.inputs;
  };
  const whole = { ...inputs, "x-seikika-sections": [{ title: "Hosting", inputs: ["provider"] }] };
  assert.deepEqual(received(whole), whole);
  for (const wrong of [
    { allOf: [{ if: null, then: {} }] }, { allOf: {} }, { allOf: [{ if: { properties: { a: { enum: "x" } } } }] },
    { allOf: [{ if: { allOf: [1] }, then: {} }] }, { "x-seikika-sections": [{ title: "A" }] },
    { properties: { a: { type: "string", enum: ["a"], enumNames: "A" } } }, { properties: { a: { type: "object", properties: { b: 1 } } } },
  ]) assert.equal(received(wrong), undefined, JSON.stringify(wrong));
});
