// Two sets of form values for a Backstage software template, from its `parameters` alone.
//
// minimal: the required fields and every default, as someone gets by filling in what the form insists on.
// full: every active field, booleans flipped from their default and enums at their last value.
//
// Pure and deterministic: the JSON Schema validator is passed in (Backstage's own, `jsonschema`), and
// the values that a picker would return are fixed here.

import { samples } from "./regex-sample.mjs";

const isObject = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
const list = (v) => (v === undefined || v === null ? [] : [v].flat());
const clone = (v) => (v === undefined ? undefined : structuredClone(v));

export const USER_TOKEN = "user-token";
const SECRET = "sample-secret";

class Unfillable extends Error {}

function dereference(schema, root) {
  let current = schema;
  for (let hops = 0; isObject(current) && typeof current.$ref === "string"; hops++) {
    if (hops > 20) throw new Unfillable(`circular $ref ${current.$ref}`);
    const { $ref, ...siblings } = current;
    if (!$ref.startsWith("#")) throw new Unfillable(`$ref to another document: ${$ref}`);
    let target = root;
    for (const segment of $ref.slice(1).split("/").filter(Boolean))
      target = target?.[decodeURIComponent(segment).replace(/~1/g, "/").replace(/~0/g, "~")];
    if (!isObject(target)) throw new Unfillable(`$ref to nothing: ${$ref}`);
    current = { ...target, ...siblings };
  }
  return current;
}

/** One schema that carries the constraints of several which describe the same field. */
function merge(schemas) {
  return schemas.reduce((a, b) => {
    const out = { ...a, ...b };
    if (Array.isArray(a.enum) && Array.isArray(b.enum)) {
      const both = a.enum.filter((x) => b.enum.some((y) => JSON.stringify(x) === JSON.stringify(y)));
      out.enum = both.length ? both : b.enum;
    }
    if (isObject(a.properties) && isObject(b.properties)) out.properties = { ...a.properties, ...b.properties };
    if (Array.isArray(a.required) && Array.isArray(b.required)) out.required = [...new Set([...a.required, ...b.required])];
    return out;
  }, {});
}

const words = (key) =>
  String(key)
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .replace(/[^A-Za-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .toLowerCase() || "value";

const FORMATS = {
  email: "ann@acme.example",
  "idn-email": "ann@acme.example",
  uri: "https://example.com/sample",
  url: "https://example.com/sample",
  "uri-reference": "https://example.com/sample",
  hostname: "sample.example.com",
  "host-name": "sample.example.com",
  ipv4: "192.0.2.1",
  "ip-address": "192.0.2.1",
  ipv6: "2001:db8::1",
  date: "2026-01-15",
  time: "12:00:00",
  "date-time": "2026-01-15T12:00:00Z",
  "data-url": "data:text/plain;name=sample.txt;base64,c2FtcGxl",
  color: "#336699",
};

function stringCandidates(key, schema) {
  const name = words(key);
  const out = [];
  if (FORMATS[schema.format]) out.push(FORMATS[schema.format]);
  // A repository URL typed into a text field, in the form that the publishing actions read.
  if (/(^|-)repo(sitory)?-ur[li]$/.test(name)) out.push("github.com?owner=acme&repo=sample-repo");
  if (/e-?mail/.test(name)) out.push(FORMATS.email);
  if (/(^|-)(url|uri|link|website|homepage)$/.test(name)) out.push(FORMATS.uri);
  if (/(^|-)port$/.test(name)) out.push("8080");
  if (/version$/.test(name)) out.push("1.0.0");
  if (/region$/.test(name)) out.push("us-east-1");
  if (/desc(ription)?$/.test(name)) out.push("A sample service");
  if (/branch$/.test(name)) out.push("main");
  if (/^owner$/.test(name)) out.push("platform");
  const compact = name.replace(/-/g, "");
  const camel = name.replace(/-(.)/g, (_, c) => c.toUpperCase());
  out.push(
    `sample-${name}`,
    `sample${camel[0].toUpperCase()}${camel.slice(1)}`,
    `sample_${name.replace(/-/g, "_")}`,
    `Sample${camel[0].toUpperCase()}${camel.slice(1)}`,
    `sample${compact}`,
    `SAMPLE_${name.replace(/-/g, "_").toUpperCase()}`,
    "sample-service", "sample", "com.acme.sample", "acme/sample", "1.0.0", "v1.0.0", "8080", "10", "1", "100",
    "10.0.0.0/16", "10.0.0.0/24", "192.0.2.1", "us-east-1", "123456789012", "https://example.com/sample",
    "https://github.com/acme/sample", "ann@acme.example", "sample.example.com", "/sample", "ABC-123", "SAMPLE", "100m",
    "1Gi", "512Mi", "2026-01-15",
  );
  return out;
}

export function makeHostType(integrations) {
  const types = new Map(integrations.map((i) => [i.host, i.type]));
  return (host) => types.get(host);
}

/** The value of RepoUrlPicker, in the order the picker writes its query. */
export function repoUrl(options, hostType) {
  const host = String(list(options.allowedHosts)[0] ?? "github.com");
  const first = (name, fallback) => String(list(options[name])[0] ?? fallback);
  const repo = first("allowedRepos", "sample-repo");
  const project = (fallback) => first("allowedProjects", fallback);
  const query = {
    azure: { repo, organization: first("allowedOrganizations", first("allowedOwners", "acme")), project: project("platform") },
    bitbucketCloud: { repo, workspace: first("allowedWorkspaces", first("allowedOwners", "acme")), project: project("PLAT") },
    bitbucketServer: { repo, project: project("PLAT") },
    gerrit: { repo, workspace: "acme" },
  }[hostType(host)] ?? { owner: first("allowedOwners", "acme"), repo };
  return `${host}?${new URLSearchParams(query)}`;
}

const NAMES = { group: "platform", user: "ann" };

/** The reference of an entity that a picker with these options would offer. */
export function entityRef(options, field = "EntityPicker") {
  const filters = list(options.catalogFilter).filter(isObject);
  const kinds = [...list(options.allowedKinds), ...list(options.allowedKind), ...filters.flatMap((f) => list(f.kind)),
    ...list(options.defaultKind)].filter((k) => typeof k === "string").map((k) => k.toLowerCase());
  const owner = /Owner|Group/.test(field);
  const kind = owner && (!kinds.length || kinds.includes("group")) ? "group" : (kinds[0] ?? "component");
  return `${kind}:default/${NAMES[kind] ?? "sample"}`;
}

function pickerValue(schema, context) {
  const field = schema["ui:field"];
  if (typeof field !== "string") return undefined;
  const options = isObject(schema["ui:options"]) ? schema["ui:options"] : {};
  const many = list(schema.type).includes("array");
  const wrap = (v) => (many ? [v] : v);
  if (/Repo.*Url|RepoUrl/.test(field)) return repoUrl(options, context.hostType);
  if (field === "EntityTagsPicker") return ["java", "data"];
  if (field === "RepoBranchPicker") return "main";
  if (field === "RepoOwnerPicker") return String(list(options.allowedOwners)[0] ?? "acme");
  if (/NamePicker$/.test(field)) return "sample-service";
  if (/^(Entity|MultiEntity|OwnedEntity|Owner|MyGroups)\w*Picker$/.test(field)) return wrap(entityRef(options, field));
  // A custom picker that filters the catalog returns a reference, whatever its name.
  if (options.catalogFilter || options.allowedKinds) return wrap(entityRef(options, field));
  return undefined;
}

export function generateInputs(parameters, { set, validate, hostType }) {
  const secrets = {};
  const context = { hostType, full: set === "full", overrides: new Map(), choices: new Map() };

  const valid = (value, schema, root) => {
    if (schema === true || schema === undefined) return true;
    const definitions = {};
    for (const k of ["definitions", "$defs"]) if (root?.[k] && !schema?.[k]) definitions[k] = root[k];
    return validate(value, isObject(schema) ? { ...schema, ...definitions } : schema).valid;
  };

  function chooseBranch(branches, value, root) {
    const open = [];
    for (const raw of branches) {
      const branch = dereference(raw, root);
      if (!isObject(branch)) continue;
      let matched = 0;
      let excluded = false;
      for (const [key, property] of Object.entries(branch.properties ?? {})) {
        if (!isObject(value) || value[key] === undefined || !isObject(property)) continue;
        if (!("const" in property) && !Array.isArray(property.enum)) continue;
        if (valid(value[key], property, root)) matched++;
        else excluded = true;
      }
      if (!excluded) open.push({ branch, matched });
    }
    const best = Math.max(0, ...open.map((o) => o.matched));
    const candidates = open.filter((o) => o.matched === best);
    return (context.full && best === 0 ? candidates.at(-1) : candidates[0])?.branch;
  }

  /** The fields that are active for `value`, each with every schema that applies to it now. */
  function activeFields(schema, value, root) {
    const properties = new Map();
    const required = new Set();
    const visit = (raw, depth) => {
      const part = dereference(raw, root);
      if (!isObject(part)) return;
      if (depth > 30) throw new Unfillable("schema nests without end");
      const next = (s) => visit(s, depth + 1);
      for (const [key, property] of Object.entries(isObject(part.properties) ? part.properties : {})) {
        const field = property === true ? {} : dereference(property, root);
        if (!isObject(field)) continue;
        properties.set(key, [...(properties.get(key) ?? []), field]);
        if (field.required === true) required.add(key);
      }
      if (Array.isArray(part.required)) part.required.forEach((k) => required.add(k));
      list(part.allOf).forEach(next);
      if (part.if !== undefined) {
        const branch = valid(value, part.if, root) ? part.then : part.else;
        if (branch !== undefined) next(branch);
      }
      for (const keyword of ["dependencies", "dependentRequired", "dependentSchemas"])
        for (const [key, dependency] of Object.entries(isObject(part[keyword]) ? part[keyword] : {})) {
          if (value[key] === undefined) continue;
          if (Array.isArray(dependency)) dependency.forEach((k) => required.add(k));
          else next(dependency);
        }
      for (const keyword of ["oneOf", "anyOf"])
        if (Array.isArray(part[keyword])) {
          const branch = chooseBranch(part[keyword], value, root);
          if (branch) next(branch);
        }
    };
    visit(schema, 0);
    return { properties, required };
  }

  const hasDefault = (schema, root, depth = 0) =>
    isObject(schema) && depth < 10 &&
    ((schema.default !== undefined && schema.default !== null) || schema.type === "null" ||
      (isObject(schema.properties) && Object.values(schema.properties).some((p) => hasDefault(isObject(p) ? dereference(p, root) : p, root, depth + 1))));

  function fillObject(schema, start, root, depth) {
    const value = start;
    const own = new Set();
    for (let round = 0; round < 1000; round++) {
      let changed = false;
      const { properties, required } = activeFields(schema, value, root);
      for (const key of own)
        if (!properties.has(key)) {
          delete value[key];
          delete secrets[key];
          own.delete(key);
          changed = true;
        }
      for (const [key, schemas] of properties) {
        const field = merge(schemas);
        if (value[key] !== undefined && valid(value[key], field, root)) continue;
        if (!context.full && value[key] === undefined && !required.has(key) && !hasDefault(field, root)) continue;
        const generated = generate(field, key, root, depth + 1);
        if (generated === undefined || JSON.stringify(generated) === JSON.stringify(value[key])) continue;
        value[key] = generated;
        own.add(key);
        changed = true;
        break; // A choice can change which fields are active, so look again after each one.
      }
      if (!changed) return value;
    }
    throw new Unfillable("the active fields never settle");
  }

  function firstValid(candidates, schema, root) {
    for (const c of candidates) if (c !== undefined && valid(c, schema, root)) return c;
    return undefined;
  }

  function string(schema, key, root) {
    const parts = [schema, ...list(schema.allOf).filter(isObject)];
    const minimum = Math.max(0, ...parts.map((p) => Number(p.minLength) || 0));
    const maximum = Math.min(Infinity, ...parts.map((p) => p.maxLength).filter(Number.isFinite));
    const patterns = parts.map((p) => p.pattern).filter((p) => typeof p === "string");
    const fit = (s) => (s.length < minimum ? s + "a".repeat(minimum - s.length) : s.slice(0, maximum));
    const candidates = stringCandidates(key, schema);
    const found = firstValid([...candidates, ...candidates.map(fit)], schema, root);
    if (found !== undefined) return found;
    for (const pattern of patterns)
      try {
        for (const sample of samples(pattern))
          for (const text of [sample, fit(sample)]) if (valid(text, schema, root)) return text;
      } catch {
        // The pattern is not a regular expression that this generator reads.
      }
    return undefined;
  }

  function number(schema, integer, root) {
    const low = schema.exclusiveMinimum === true ? schema.minimum + 1 : (schema.minimum ?? (typeof schema.exclusiveMinimum === "number" ? schema.exclusiveMinimum + 1 : undefined));
    const high = schema.exclusiveMaximum === true ? schema.maximum - 1 : schema.maximum;
    const step = schema.multipleOf ?? 1;
    const base = low === undefined ? Math.min(step, high ?? step) : Math.ceil(low / step) * step;
    const more = [base + step, base, low, high, 0, 1, integer ? undefined : 0.5];
    return firstValid(context.full ? more : [base, ...more], schema, root);
  }

  function array(schema, key, root, depth) {
    const minimum = Number(schema.minItems) || 0;
    const maximum = Number.isFinite(schema.maxItems) ? schema.maxItems : Infinity;
    const size = Math.min(maximum, Math.max(minimum, context.full ? 2 : 0));
    const items = Array.isArray(schema.items) ? undefined : dereference(schema.items ?? { type: "string" }, root);
    if (!items) return schema.items.map((item, i) => generate(dereference(item, root), `${key}-${i + 1}`, root, depth + 1));
    if (Array.isArray(items.enum)) {
      const unique = [...new Set(items.enum)];
      const chosen = context.full ? unique.slice(-size || unique.length) : unique.slice(0, size);
      return size === 0 ? [] : chosen;
    }
    const out = [];
    for (let i = 0; i < size; i++) {
      const item = generate(items, i ? `${key}-${i + 1}` : key, root, depth + 1);
      if (item === undefined) break;
      if (schema.uniqueItems && out.some((o) => JSON.stringify(o) === JSON.stringify(item))) break;
      out.push(item);
    }
    return out;
  }

  function generate(raw, key, root, depth) {
    const schema = dereference(raw, root);
    if (depth > 12) throw new Unfillable("schema nests without end");
    const options = isObject(schema["ui:options"]) ? schema["ui:options"] : {};
    const secretsKey = options.requestUserCredentials?.secretsKey;
    if (typeof secretsKey === "string") secrets[secretsKey] = USER_TOKEN;
    if (schema["ui:field"] === "Secret") {
      // SecretInput keeps the text out of the values: the task sees asterisks there and the text in `secrets`.
      secrets[key] = SECRET;
      return "*".repeat(SECRET.length);
    }
    const type = list(schema.type).find((t) => t !== "null") ??
      (schema.properties ? "object" : schema.items ? "array" : undefined);
    if ("const" in schema) return clone(schema.const);
    if (schema.type === "null") return null; // A caption: the form submits null for it.
    const override = context.overrides.get(key);
    if (override !== undefined && valid(override, schema, root)) return clone(override);
    if (type === "boolean" || Array.isArray(schema.enum)) context.choices.set(key, schema.enum ?? [true, false]);
    const byDefault = schema.default !== null && valid(schema.default, schema, root) ? clone(schema.default) : undefined;
    if (Array.isArray(schema.enum)) {
      const usable = schema.enum.filter((v) => valid(v, schema, root));
      if (!usable.length) throw new Unfillable(`field ${key}: no value of its enum satisfies its schema`);
      if (context.full) return clone(type === "boolean" && byDefault !== undefined ? (usable.find((v) => v !== byDefault) ?? byDefault) : usable.at(-1));
      return byDefault ?? clone(usable[0]);
    }
    if (type === "boolean") {
      const wanted = context.full ? !(byDefault ?? false) : (byDefault ?? true);
      return valid(wanted, schema, root) ? wanted : !wanted;
    }
    if (type === "object" && (!schema["ui:field"] || isObject(schema.properties))) {
      const start = isObject(schema.default) ? clone(schema.default) : {};
      return fillObject(schema, start, root, depth);
    }
    if (byDefault !== undefined && !(context.full && type === "array" && !byDefault.length)) return byDefault;
    const picked = pickerValue(schema, context);
    if (picked !== undefined && valid(picked, schema, root)) return picked;
    for (const keyword of ["oneOf", "anyOf"])
      if (Array.isArray(schema[keyword])) {
        const { [keyword]: branches, ...rest } = schema;
        const ordered = context.full ? [...branches].reverse() : branches;
        for (const branch of ordered) {
          const value = generate(merge([rest, dereference(branch, root)]), key, root, depth + 1);
          if (value !== undefined && valid(value, schema, root)) return value;
        }
      }
    let value;
    if (type === "object") value = {};
    else if (type === "array") value = array(schema, key, root, depth);
    else if (type === "integer" || type === "number") value = number(schema, type === "integer", root);
    else if (type === "null") value = null;
    else value = string(schema, key, root);
    if (value === undefined || !valid(value, schema, root))
      throw new Unfillable(`field ${key}: no valid value for ${JSON.stringify({ type: schema.type, pattern: schema.pattern, minLength: schema.minLength, maxLength: schema.maxLength, format: schema.format })}`);
    return value;
  }

  const pages = list(parameters);
  function attempt(overrides) {
    context.overrides = overrides;
    context.choices = new Map();
    for (const key of Object.keys(secrets)) delete secrets[key];
    const values = {};
    const problems = [];
    try {
      for (const [index, page] of pages.entries()) {
        if (!isObject(page)) throw new Unfillable(`page ${index + 1} is not an object`);
        fillObject(page, values, page, 0);
      }
      for (const [index, page] of pages.entries())
        problems.push(...validate(values, page).errors.map((e) => `page ${index + 1}: ${e.stack}`));
    } catch (error) {
      problems.push(error instanceof Unfillable ? error.message : `${error.name}: ${error.message}`);
      return { problems, weight: Infinity, choices: context.choices };
    }
    return { problems, weight: problems.length, values, secrets: { ...secrets }, choices: context.choices };
  }

  // Some forms accept only one answer to a question, for example a `dependencies` whose `oneOf` describes
  // `true` alone. When the usual choice cannot be submitted, change one choice at a time while that helps.
  let overrides = new Map();
  let best = attempt(overrides);
  const first = best;
  search: for (let round = 0; round < 5 && best.problems.length; round++) {
    let better;
    let tries = 0;
    for (const [key, choices] of best.choices)
      for (const choice of choices) {
        if (++tries > 200) break;
        const next = new Map(overrides).set(key, choice);
        const result = attempt(next);
        if (result.weight >= (better?.result ?? best).weight) continue;
        better = { next, result };
        if (!result.problems.length) {
          best = result;
          break search;
        }
      }
    if (!better) break;
    ({ next: overrides, result: best } = better);
  }
  if (best.problems.length) return { ok: false, reason: first.problems.join("; ") };
  return { ok: true, values: best.values, secrets: best.secrets };
}
