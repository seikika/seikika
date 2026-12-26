import assert from "node:assert/strict";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
const root = fileURLToPath(new URL("../../../", import.meta.url));
const vite = await createServer({ root, configFile: false, server: { middlewareMode: true, ws: false }, appType: "custom" });
after(() => vite.close());
const { exampleFrom } = await vite.ssrLoadModule("/npm/ui/src/api-example.ts");
const field = (name, schema, required = false) => ({ name, required, schema });
const made = (schema, direction = "request", media = "application/json") => {
  const text = exampleFrom(media, schema, direction);
  return text === undefined ? undefined : JSON.parse(text);
};

test("a body uses the values the schema gives before it makes any up", () => {
  assert.deepEqual(made({ type: "object", properties: [
    field("amount", { type: "integer", example: "1250" }, true),
    field("currency", { type: "string", enum: ["EUR", "USD"] }, true),
    field("kind", { type: "string", const: "\"refund\"" }),
    field("notify", { type: "boolean", default: "false" }),
    field("priority", { type: "integer", enum: ["3", "5"] }),
    field("at", { type: "string", format: "date-time" }),
    field("count", { type: "integer", minimum: "10" }),
    field("share", { type: "number", maximum: "0.5" }),
    field("code", { type: "string", minLength: "8" }),
    field("lines", { type: "array", items: { type: "string", maxLength: "3" } }),
    field("labels", { type: "object", values: { type: "string" } }),
    field("note", { type: "string or null" }),
  ] }), { amount: 1250, currency: "EUR", kind: "refund", notify: false, priority: 3, at: "2027-01-15T09:30:00Z", count: 10, share: 0.5,
    code: "stringxx", lines: ["str"], labels: { key: "string" }, note: "string" });
});

test("a request leaves out what the server sets, a response what only a client sends", () => {
  const schema = { type: "object", properties: [
    field("id", { type: "string", readOnly: true }), field("secret", { type: "string", writeOnly: true }),
    field("old", { type: "string", deprecated: true }), field("name", { type: "string" }),
  ] };
  assert.deepEqual(made(schema), { secret: "string", name: "string" });
  assert.deepEqual(made(schema, "response"), { id: "string", name: "string" });
});

test("combined schemas give one body", () => {
  assert.deepEqual(made({ allOf: [{ type: "object", properties: [field("a", { type: "integer" })] }], type: "object", properties: [field("b", { type: "integer" })] }), { a: 1, b: 1 });
  assert.deepEqual(made({ oneOf: [{ external: "other.yaml" }, { type: "object", properties: [field("c", { type: "integer" })] }] }), { c: 1 });
  assert.equal(made({ anyOf: [{ type: "string" }, { type: "integer" }] }), "string");
});

test("no example is made where the definition says too little", () => {
  assert.equal(made({ type: "object", truncated: true, properties: [field("a", { type: "string" })] }), undefined);
  assert.equal(made({ type: "object", properties: [field("a", { type: "object", truncated: true }, true)] }), undefined);
  assert.equal(made({ type: "object", properties: [] }), undefined);
  assert.equal(made(null), undefined);
  assert.equal(made({ external: "other.yaml" }), undefined);
  assert.equal(made({ type: "object", properties: [field("a", { type: "string" })] }, "request", "application/xml"), undefined);
  assert.deepEqual(made({ type: "object", properties: [field("next", { recursive: true, name: "Node" }), field("must", {}, true)] }), { must: null });
});

test("a cut value and a field named like a prototype are harmless", () => {
  assert.deepEqual(made({ type: "object", properties: [field("a", { type: "string", example: "\"cut" }, true)] }), { a: "string" });
  const text = exampleFrom("application/problem+json; charset=utf-8", { type: "object", properties: [field("__proto__", { type: "string" })] }, "response");
  assert.equal(text, "{\n  \"__proto__\": \"string\"\n}");
});
