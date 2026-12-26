import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { test } from "node:test";
import { entityRef, generateInputs, makeHostType, repoUrl } from "./inputs.mjs";
import { samples } from "./regex-sample.mjs";
import { integrationsOf } from "./world.mjs";

const engine = process.env.BACKSTAGE_ENGINE ?? "/tmp/tpl/bsarm";
const installed = existsSync(join(engine, "node_modules/jsonschema"));
const options = installed ? {} : { skip: `install engine/ and name it in BACKSTAGE_ENGINE (looked in ${engine})` };
const jsonschema = installed && createRequire(join(engine, "package.json"))("jsonschema");
const hostType = makeHostType([...integrationsOf({}), { host: "bitbucket.acme.example", type: "bitbucketServer" }]);
const inputs = (parameters, set) => generateInputs(parameters, { set, validate: (v, s) => jsonschema.validate(v, s), hostType });
const values = (parameters, set) => {
  const result = inputs(parameters, set);
  assert.equal(result.ok, true, result.reason);
  return result.values;
};

test("minimal has the required fields and the defaults, full has every field", options, () => {
  const page = {
    required: ["name"],
    properties: {
      name: { type: "string" }, note: { type: "string" }, port: { type: "integer", default: 80 },
      public: { type: "boolean", default: true }, size: { type: "string", enum: ["s", "m", "l"], default: "m" },
    },
  };
  assert.deepEqual(values(page, "minimal"), { name: "sample-name", port: 80, public: true, size: "m" });
  assert.deepEqual(values(page, "full"), { name: "sample-name", note: "sample-note", port: 80, public: false, size: "l" });
});

test("a dependency's branch follows the value that was chosen", options, () => {
  const page = {
    properties: { cloud: { type: "string", enum: ["aws", "gcp"], default: "aws" } },
    dependencies: {
      cloud: {
        oneOf: [
          { properties: { cloud: { enum: ["aws"] }, region: { type: "string" } }, required: ["region"] },
          { properties: { cloud: { enum: ["gcp"] }, project: { type: "string" } }, required: ["project"] },
        ],
      },
    },
  };
  assert.deepEqual(values(page, "minimal"), { cloud: "aws", region: "us-east-1" });
  assert.deepEqual(values(page, "full"), { cloud: "gcp", project: "sample-project" });
});

test("if and then see values of earlier pages", options, () => {
  const pages = [
    { properties: { database: { type: "boolean", default: false } } },
    { if: { properties: { database: { const: true } } }, then: { properties: { engine: { type: "string" } }, required: ["engine"] }, else: { properties: { reason: { type: "string" } } } },
  ];
  assert.deepEqual(values(pages, "minimal"), { database: false });
  assert.deepEqual(values(pages, "full"), { database: true, engine: "sample-engine" });
});

test("when only one answer can be submitted, that answer is chosen", options, () => {
  const page = {
    properties: { schedule: { type: "boolean", default: false } },
    dependencies: { schedule: { oneOf: [{ properties: { schedule: { const: true }, cron: { type: "string" } }, required: ["cron"] }] } },
  };
  assert.deepEqual(values(page, "minimal"), { schedule: true, cron: "sample-cron" });
});

test("patterns, lengths and numbers are satisfied", options, () => {
  const page = {
    required: ["code", "short", "count", "arn"],
    properties: {
      code: { type: "string", pattern: "^[A-Z]{2}-\\d{4}$" },
      short: { type: "string", maxLength: 5, pattern: "^[a-z]+$" },
      count: { type: "integer", minimum: 3, maximum: 9, multipleOf: 3 },
      arn: { type: "string", pattern: "^arn:(aws|aws-cn):iam::[0-9]{12}:role/[\\w+=,.@-]+$" },
    },
  };
  for (const set of ["minimal", "full"]) assert.equal(jsonschema.validate(values(page, set), page).valid, true);
});

test("references, arrays and nested objects are filled", options, () => {
  const page = {
    definitions: { port: { type: "object", required: ["number"], properties: { number: { type: "integer", minimum: 1 } } } },
    required: ["ports"],
    properties: { ports: { type: "array", minItems: 1, items: { $ref: "#/definitions/port" } }, tags: { type: "array", uniqueItems: true, items: { type: "string", enum: ["a", "b", "c"] } } },
  };
  assert.deepEqual(values(page, "minimal"), { ports: [{ number: 1 }] });
  assert.deepEqual(values(page, "full"), { ports: [{ number: 2 }, { number: 2 }], tags: ["b", "c"] });
});

test("pickers return what they return in Backstage", options, () => {
  const page = {
    properties: {
      repoUrl: { type: "string", "ui:field": "RepoUrlPicker", "ui:options": { allowedHosts: ["github.com"], allowedOwners: ["octo"], requestUserCredentials: { secretsKey: "TOKEN" } } },
      owner: { type: "string", "ui:field": "OwnerPicker" },
      system: { type: "string", "ui:field": "EntityPicker", "ui:options": { catalogFilter: { kind: "System" } } },
      password: { type: "string", "ui:field": "Secret" },
      odd: { type: "array", items: { type: "string" }, "ui:field": "SomethingOfOurs" },
    },
  };
  const result = inputs(page, "full");
  assert.deepEqual(result.values, {
    repoUrl: "github.com?owner=octo&repo=sample-repo", owner: "group:default/platform", system: "system:default/sample",
    password: "*************", odd: ["sample-odd", "sample-odd-2"],
  });
  assert.deepEqual(result.secrets, { TOKEN: "user-token", password: "sample-secret" });
});

test("each host has its own query", () => {
  assert.equal(repoUrl({ allowedHosts: ["dev.azure.com"] }, hostType), "dev.azure.com?repo=sample-repo&organization=acme&project=platform");
  assert.equal(repoUrl({ allowedHosts: ["bitbucket.org"] }, hostType), "bitbucket.org?repo=sample-repo&workspace=acme&project=PLAT");
  assert.equal(repoUrl({ allowedHosts: ["bitbucket.acme.example"] }, hostType), "bitbucket.acme.example?repo=sample-repo&project=PLAT");
  assert.equal(repoUrl({ allowedHosts: ["gitlab.com"] }, hostType), "gitlab.com?owner=acme&repo=sample-repo");
  assert.equal(entityRef({ allowedKinds: ["User"] }, "OwnerPicker"), "user:default/ann");
});

test("a form that nobody can submit is reported, not invented", options, () => {
  assert.match(inputs({ required: ["ghost"], properties: {} }, "minimal").reason, /requires property "ghost"/);
  assert.match(inputs({ properties: { a: { $ref: "#/definitions/none" } } }, "full").reason, /\$ref to nothing/);
  assert.match(inputs({ required: ["a"], properties: { a: { type: "string", pattern: "^(?=b)a$" } } }, "minimal").reason, /field a: no valid value/);
});

test("samples match ordinary patterns", () => {
  for (const pattern of ["^[a-z0-9]+(?:-[a-z0-9]+)*$", "^v?\\d+\\.\\d+\\.\\d+$", "^(dev|prod)$", "^[^\\s]{8,}$", "^\\S+@\\S+\\.\\S+$"])
    assert.ok([...samples(pattern)].some((s) => new RegExp(pattern, "u").test(s)), pattern);
});
