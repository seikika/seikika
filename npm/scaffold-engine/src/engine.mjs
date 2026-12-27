// The parts of Backstage's scaffolder that decide what a template says: its expression engine, its YAML
// library and its glob matcher, with the filters that the scaffolder adds. `crates/seikika-scaffold`
// runs this bundle in an embedded interpreter that has no file system, network or clock of the host.
//
// Every entry point takes and returns JSON text, because that is what crosses into Rust.

import { createTemplateRenderer } from "nunjitsu";
import picomatch from "picomatch/posix.js";
import * as yaml from "yaml";
import jsonata from "jsonata";
import { fixed, importOne, manifest, NAMES, seeded, stored } from "./import.mjs";

/** Host name → the kind of source host it is, as the operator configured it. */
let hosts = {};
let statusAsked = false;
let failed = false;

// `random` is the only filter that draws numbers. They follow from a seed, so that what a person
// confirmed in a preview is what the run writes.
let seed = 0;
globalThis.crypto = {
  getRandomValues(array) {
    for (let i = 0; i < array.length; i++) {
      seed = seed === 0 ? 0 : (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      array[i] = seed === 0 ? 0 : seed ^ (seed >>> 15);
    }
    return array;
  },
};

// Expressions can ask what time it is. The answer has to be the same in the run as in the preview.
let now = 0;
const HostDate = Date;
globalThis.Date = class Date extends HostDate {
  constructor(...args) {
    super(...(args.length ? args : [now]));
  }
  static now() {
    return now;
  }
};

// The YAML library warns about odd input there, and nobody reads it here.
const quiet = () => {};
globalThis.console = { log: quiet, info: quiet, warn: quiet, error: quiet, debug: quiet };

const isObject = (value) => typeof value === "object" && value !== null && !Array.isArray(value);

function get(object, path) {
  const keys = Array.isArray(path) ? path : typeof path === "string" && !(isObject(object) && path in object)
    ? path.replace(/\[(?:(["'])(.*?)\1|([^\]]*))\]/g, (_, _quote, quoted, bare) => `.${quoted ?? bare}`).replace(/^\./, "").split(".") : [path];
  let value = object;
  for (const key of keys) {
    if (value === undefined || value === null) return undefined;
    value = value[key];
  }
  return value;
}

const REQUIRED = {
  bitbucketCloud: ["workspace", "project", "repo"], bitbucketServer: ["project", "repo"], azure: ["project", "repo"],
  gitea: ["repo"], gerrit: ["repo"], gitlab: ["owner", "repo"],
};

function parseRepoUrl(repoUrl) {
  const parsed = JSON.parse(globalThis.__hostUrl(`https://${repoUrl}`));
  if (!parsed) throw new Error(`Invalid repo URL passed to publisher, got ${repoUrl}`);
  const { host, query } = parsed;
  const type = hosts[host];
  if (!type) throw new Error(`No matching integration configuration for host ${host}, please check your integrations config`);
  const part = (name) => (name in query ? query[name].replace(/^\/+|\/+$/g, "") : undefined);
  const required = type === "gitlab" && part("project") ? [] : REQUIRED[type] ?? ["repo", "owner"];
  for (const name of required)
    if (!query[name]) throw new Error(`Invalid repo URL passed to publisher: https://${repoUrl}, missing ${name}`);
  return { host, owner: part("owner"), repo: part("repo"), organization: part("organization"), workspace: part("workspace"), project: part("project") };
}

function parseEntityRef(ref, context) {
  if (!ref) throw new Error("Entity reference must not be empty");
  let parts = ref;
  if (typeof ref === "string") {
    const slash = ref.indexOf("/");
    let colon = ref.indexOf(":");
    if (slash !== -1 && slash < colon) colon = -1;
    parts = {
      kind: colon === -1 ? undefined : ref.slice(0, colon),
      namespace: slash === -1 ? undefined : ref.slice(colon + 1, slash),
      name: ref.slice(Math.max(colon + 1, slash + 1)),
    };
    if (parts.kind === "" || parts.namespace === "" || parts.name === "")
      throw new TypeError(`Entity reference "${ref}" was not on the form [<kind>:][<namespace>/]<name>`);
  }
  const kind = parts.kind ?? context?.defaultKind;
  const namespace = parts.namespace ?? (context?.defaultNamespace || "default");
  for (const [label, value] of Object.entries({ kind, namespace, name: parts.name }))
    if (!value) throw new Error(`Entity reference ${JSON.stringify(ref)} had missing or empty ${label}`);
  return { kind, namespace, name: parts.name };
}

const filters = {
  parseRepoUrl: (url) => parseRepoUrl(url),
  parseEntityRef: (ref, context) => parseEntityRef(ref, context),
  pick: (value, path) => get(value, path),
  projectSlug: (url) => {
    const { owner, repo } = parseRepoUrl(url);
    return `${owner}/${repo}`;
  },
};

const steps = createTemplateRenderer({
  allowRegexExecution: true,
  filters,
  globals: {
    always: () => {
      statusAsked = true;
      return true;
    },
    failure: () => {
      statusAsked = true;
      return failed;
    },
  },
});

/** Render every string of a value. A string whose expression fails stays as it was written. */
function renderAll(value, context) {
  if (value === undefined) return undefined;
  return JSON.parse(JSON.stringify(value), (_key, item) => {
    if (typeof item !== "string") return item;
    try {
      return steps.renderValue(item, context, { coercion: "json" });
    } catch {
      return item;
    }
  });
}

const truthy = (value) => (Array.isArray(value) ? value.length > 0 : Boolean(value));

/** Backstage drops an output link or text whose `if` does not hold. */
const conditional = (items) => items.flatMap((item) => {
  if (!isObject(item) || !("if" in item)) return [item];
  const { if: condition, ...rest } = item;
  return truthy(condition) ? [rest] : [];
});

/**
 * The run: the template's steps, what expressions can read, and the step that is running. It lives here
 * and not in Rust because the order of an object's keys shows in the files that a template writes.
 */
let run;

const withSecrets = (each) => ({ ...run.context, secrets: run.secrets, ...(each ? { each } : {}) });

/** What a step does now: whether it runs, and its input for each iteration. */
function plan({ index, hasFailed }) {
  const step = run.steps[index];
  statusAsked = false;
  failed = Boolean(hasFailed);
  const condition = typeof step.if === "string" && step.each === undefined ? truthy(renderAll(step.if, run.context)) : step.if !== false;
  if (hasFailed) {
    if (typeof step.if !== "string") return { skipped: true };
    if (step.each !== undefined) renderAll(step.if, run.context);
    if (!statusAsked) return { skipped: true };
  }
  if (!condition) return { skipped: true };
  const over = step.each === undefined ? undefined : renderAll(step.each, withSecrets());
  if (step.each !== undefined && (over === null || typeof over !== "object"))
    throw new Error(`Invalid value on action ${step.action}.each parameter, "${step.each}" must resolve to an array or object`);
  run.output = {};
  run.iterations = (over === undefined ? [undefined] : Object.entries(over).map(([key, value]) => ({ key, value }))).map((each) => ({
    key: each?.key,
    run: !each || !step.if || truthy(renderAll(step.if, withSecrets(each))),
    input: step.input ? renderAll(step.input, withSecrets(each)) : {},
  }));
  return { iterations: run.iterations };
}

function emit(name, value) {
  if (value === undefined) return;
  if (run.repeats) (run.output[name] ??= []).push(value);
  else run.output[name] = value;
}

let files;

const union = (a, b) => (Array.isArray(a) ? [...new Set(a.concat(b))] : undefined);
const take = (a, b) => (Array.isArray(a) ? b : undefined);

/** lodash's mergeWith, over values that came from JSON or YAML. */
function merge(target, source, customise) {
  if (!isObject(source) && !Array.isArray(source)) return target;
  for (const key of Object.keys(source)) {
    if (key === "__proto__" || key === "constructor") continue;
    const [old, value] = [target[key], source[key]];
    const chosen = isObject(value) || Array.isArray(value) ? customise(old, value) : undefined;
    if (chosen !== undefined) target[key] = chosen;
    else if (isObject(value)) target[key] = merge(isObject(old) || Array.isArray(old) ? old : {}, value, customise);
    else if (Array.isArray(value)) target[key] = merge(Array.isArray(old) ? old : [], value, customise);
    else if (value !== undefined) target[key] = customise(old, value) ?? value;
  }
  return target;
}

function mergeYaml(text, content, { mergeArrays, options, field }) {
  const documents = yaml.parseAllDocuments(text);
  if (documents.length === 0) throw new Error("No documents found in the input content. Please provide a valid YAML file.");
  const customise = mergeArrays ? union : take;
  if (documents.length > 1 && !field)
    throw new Error("Multiple documents found in the input content. Please provide a key and value to use to find the document to merge into.");
  return documents.map((document) => {
    const value = document.toJSON();
    if (documents.length === 1) return merge(value, content, customise);
    const found = document.get(field.key);
    if (typeof found !== "string" && typeof found !== "number")
      throw new Error(`The value at "${field.key}" defined in useDocumentIncludingField must be a string or a number.`);
    return String(found) === field.value ? merge(value, content, customise) : value;
  }).map((value) => yaml.stringify(value, options)).join("---\n");
}

const parsers = {
  yaml: (text) => yaml.parse(text),
  json: (text) => JSON.parse(text),
  multiyaml: (text) => yaml.parseAllDocuments(text).map((document) => document.toJSON()),
};

const plain = (value) => (value === undefined ? undefined : JSON.parse(JSON.stringify(value)));

/** The template in a file: its document number `doc` when it is one, or the first one there is. */
function template(text, doc) {
  const documents = yaml.parseAllDocuments(text, { merge: false }).map((d) => (d.errors.length ? { error: String(d.errors[0]) } : { value: d.toJSON() }))
    .filter((d) => d.error || isObject(d.value));
  const wanted = documents[doc ?? -1] ?? documents.find((d) => d.value?.kind === "Template") ?? documents[0];
  if (wanted?.error) throw new Error(wanted.error);
  const entity = wanted?.value;
  if (entity?.kind !== "Template") throw new Error("the file holds no Template");
  if (entity.apiVersion !== "scaffolder.backstage.io/v1beta3") throw new Error(`${entity.apiVersion} templates are not supported, only scaffolder.backstage.io/v1beta3`);
  if (typeof entity.metadata?.name !== "string") throw new Error("the template has no metadata.name");
  if (!Array.isArray(entity.spec?.steps) || !entity.spec.steps.length) throw new Error("the template has no steps");
  return entity;
}

/** The template once its includes are in place, which can hold whole steps. */
function complete(text, doc) {
  const entity = template(text, doc);
  if (entity.spec.steps.some((step) => typeof step?.action !== "string")) throw new Error("a step names no action");
  return entity;
}

const LOADERS = {
  $yaml: (text) => {
    const documents = yaml.parseAllDocuments(text, { merge: false });
    if (documents.length !== 1) throw new Error(`expected one YAML document, found ${documents.length}`);
    if (documents[0].errors.length) throw new Error(String(documents[0].errors[0]));
    return documents[0].toJSON();
  },
  $json: (text) => JSON.parse(text),
  $text: (text) => text,
};

/** Replace each `{$yaml: address}`, as the catalog does when it reads a template. */
function included(value, load) {
  if (Array.isArray(value)) return value.map((item) => included(item, load));
  if (!isObject(value)) return value;
  const keys = Object.keys(value);
  if (keys.length === 1 && keys[0] in LOADERS && typeof value[keys[0]] === "string") return load(keys[0], value[keys[0]]);
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, included(item, load)]));
}

const REPOSITORY_FIELDS = new Set(["RepoUrlPicker", "RepoBranchPicker"]);
const ENTITY_FIELDS = new Set(["OwnerPicker", "EntityPicker", "OwnedEntityPicker", "MyGroupsPicker", "MultiEntityPicker"]);

/** The parts of a schema that apply only for some answers. */
const branches = (schema) => [
  ...[schema.allOf, schema.anyOf, schema.oneOf].flat(), schema.then, schema.else, ...Object.values(schema.dependencies ?? {}),
].filter((part) => isObject(part));

const isSecret = (field) => field?.["ui:field"] === "Secret";

/** The form without the secrets that it requires: the connector has them, and an answer never does. */
function withoutSecrets(section) {
  const names = new Set();
  const find = (part) => {
    for (const [name, field] of Object.entries(part.properties ?? {})) if (isSecret(field)) names.add(name);
    branches(part).forEach(find);
  };
  find(section);
  const strip = (value) => {
    if (Array.isArray(value)) return value.map(strip);
    if (!isObject(value)) return value;
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, key === "required" && Array.isArray(item) ? item.filter((name) => !names.has(name)) : strip(item)]));
  };
  return names.size ? strip(section) : section;
}

/** An answer in the form that the field in Backstage's page would give it. */
function answered(field, value, where) {
  const options = field["ui:options"] ?? {};
  if (Array.isArray(value)) return value.map((item) => answered({ ...field.items, "ui:field": field["ui:field"] }, item, where));
  if (isObject(value) && isObject(field.properties)) return completed([field], value, where);
  if (typeof value !== "string" || !value) return value;
  if (REPOSITORY_FIELDS.has(field["ui:field"]) && !value.includes("?")) {
    const { host, account } = where.find(({ host }) => options.allowedHosts?.includes(host)) ?? where[0];
    const owner = options.allowedOwners?.length === 1 ? options.allowedOwners[0] : account;
    return `${host}?owner=${encodeURIComponent(owner)}&repo=${encodeURIComponent(value)}`;
  }
  // An imported form takes a list of objects as YAML text.
  if (["array", "object"].includes(field.type ?? (field.items ? "array" : field.properties ? "object" : undefined))) {
    try {
      return yaml.parse(value);
    } catch (error) {
      throw new Error(`${field.title ?? "an answer"} is not valid YAML: ${error.message.split("\n")[0]}`, { cause: error });
    }
  }
  if (ENTITY_FIELDS.has(field["ui:field"])) return value.replace(/^([^:/]+):([^:/]+)$/, "$1:default/$2");
  return value;
}

/** The answers in the order of the form, with the defaults that Backstage's page fills in. */
function completed(sections, values, where) {
  const out = {};
  // The person cannot change these in Backstage's form.
  const set = new Set();
  const visit = (schema, always) => {
    for (const [name, field] of Object.entries(seeded(schema))) {
      if (!isObject(field)) continue;
      if (fixed(field)) set.add(name);
      const given = Object.hasOwn(values, name) && !fixed(field) ? values[name] : undefined;
      const value = given ?? (always ? field.default : undefined);
      if (value !== undefined && !Object.hasOwn(out, name)) out[name] = answered(field, value, where);
    }
    for (const part of branches(schema)) visit(part, false);
  };
  for (const section of sections) visit(section, true);
  return { ...out, ...Object.fromEntries(Object.entries(values).filter(([name]) => !Object.hasOwn(out, name) && !set.has(name))) };
}

/** The hosts, with one that the steps publish to first: a picker does not have to say which it is for. */
function ordered(hosts, steps) {
  const actions = steps.map((step) => String(step.action));
  const publishes = ({ kind }) => actions.some((action) => action.startsWith(`${kind}:`) || action.startsWith(`publish:${kind}`));
  return [...hosts].sort((a, b) => publishes(b) - publishes(a));
}

/** The names that a template's steps read from `secrets`. A `token` input is not used here. */
function secretNames(value, found = new Set()) {
  if (Array.isArray(value)) for (const item of value) secretNames(item, found);
  else if (isObject(value)) {
    for (const [key, item] of Object.entries(value)) if (key !== "token") secretNames(item, found);
  } else if (typeof value === "string") {
    for (const [expression] of value.matchAll(/\$\{\{.*?\}\}/gs))
      for (const [, dotted, quoted] of expression.matchAll(/\bsecrets(?:\.(\w+)|\[["']([^"']+)["']\])/g)) found.add(dotted ?? quoted);
  }
  return found;
}

/** A connector has access to one GitLab and one Gitea, with the account of the first template that needs it. */
function oneOfEach(one, imported) {
  const first = imported.map((other) => other.second).find((second) => second && second.kind === one.second?.kind);
  if (!first) return;
  const { host, account, kind } = one.second;
  if (host !== first.host) {
    one.notes.push({ level: "unsupported", at: kind, message: `publishes to ${host}, and the connector has access to one ${NAMES[kind]}, ${first.host}` });
    one.status = "unsupported";
  } else if (account !== first.account) one.template.owners = [...new Set([...(one.template.owners ?? []), `${first.host}/${account}`])];
}

const input = () => run.input;

const calls = {
  configure(options) {
    hosts = options.hosts;
    seed = options.seed >>> 0;
    now = options.now;
  },
  /** The files that a template includes, by the address it writes. */
  includes({ text, doc }) {
    const found = new Set();
    included(template(text, doc), (_loader, address) => found.add(address));
    return [...found];
  },
  /** The name of each template in a file. Only the first one runs. */
  names: ({ text }) => yaml.parseAllDocuments(text, { merge: false }).filter((d) => !d.errors.length).map((d) => d.toJSON()).filter((e) => e?.kind === "Template").map((e) => String(e.metadata?.name)),
  /** The documents of a Kubernetes manifest, as js-yaml reads them for Backstage's actions. */
  documents({ text }) {
    const found = [yaml.parseAllDocuments(text, { merge: true })].flat();
    for (const { errors } of found) if (errors.length) throw errors[0];
    return found.map((d) => d.toJSON()).filter((d) => d !== null && d !== undefined);
  },
  include: ({ text, doc, files }) => JSON.stringify(included(template(text, doc), (loader, address) => LOADERS[loader](files[address]))),
  /** What the page of Backstage would send for the answers of a Seikika action's form. */
  answers({ text, doc, values, hosts }) {
    const { parameters, steps } = template(text, doc).spec;
    const sections = [parameters ?? []].flat().filter(isObject);
    return { sections: sections.filter((s) => !("when" in s)).map(withoutSecrets), parameters: JSON.stringify(completed(sections, values, ordered(hosts, steps))), secrets: [...secretNames(steps)] };
  },
  /** The action, settings and notes for each template, and the manifest that holds them. */
  import({ templates, options }) {
    const [imported, refused] = [[], []];
    const names = new Set(options.portal?.names);
    for (const { text, path } of templates) {
      try {
        const entity = complete(text);
        const one = { ...importOne(entity, { ...options, path, secrets: [...secretNames(entity.spec.steps)] }), path };
        for (let suffix = 2, { name } = one; names.has(one.name); suffix++) one.name = one.action.name = `${name}-${suffix}`;
        names.add(one.name);
        stored(one);
        oneOfEach(one, imported);
        imported.push(one);
      } catch (error) {
        refused.push(`${path}: ${error.message}`);
      }
    }
    return { manifest: manifest(imported, options), templates: imported.map(({ name, path, notes, status }) => ({ name, path, status, notes })), refused };
  },
  start({ text, doc, parameters, user, secrets, environment, task }) {
    const entity = complete(text, doc);
    run = {
      steps: entity.spec.steps.map((step, index) => ({ ...step, id: step.id ?? `step-${index + 1}`, name: step.name ?? step.action })),
      result: entity.spec.output ?? {},
      secrets,
      context: { parameters, user, environment: environment ?? { parameters: {}, secrets: {} }, steps: {}, context: { task: { id: task } } },
    };
    const { name, namespace, title, description, tags } = entity.metadata;
    return { metadata: { name, namespace, title, description, tags }, type: entity.spec.type, steps: run.steps.map(({ id, action, name }) => ({ id, action, name })) };
  },
  plan({ index, hasFailed }) {
    run.repeats = run.steps[index].each !== undefined;
    return plan({ index, hasFailed });
  },
  select({ iteration }) {
    run.input = run.iterations[iteration].input;
  },
  emit: ({ name, value }) => emit(name, value),
  endStep({ index }) {
    run.context.steps[run.steps[index].id] = { output: run.output };
  },
  finish() {
    const output = renderAll(run.result, run.context);
    for (const key of ["links", "text"]) if (Array.isArray(output?.[key])) output[key] = conditional(output[key]);
    return output ?? {};
  },
  /** Start rendering files with the values of the running step. `text` renders one with them. */
  files() {
    const { values, cookiecutterCompat, trimBlocks, lstripBlocks } = input();
    const renderer = createTemplateRenderer({ allowRegexExecution: true, filters, cookiecutterCompat, trimBlocks, lstripBlocks });
    files = { renderer, context: renderer.prepareContext({ [cookiecutterCompat ? "cookiecutter" : "values"]: values }) };
  },
  text: ({ text }) => files.renderer.render(text, files.context),
  /** Which entries the patterns match, as fast-glob matches them. A directory ends with a slash. */
  glob({ patterns, entries, dot }) {
    const directories = new Set(entries.filter((e) => e.endsWith("/")).map((e) => e.slice(0, -1)));
    const clean = (pattern) => {
      const bare = pattern.replace(/^(?:\.\/)+/, "").replace(/^\.$/, "");
      if (!bare) return "**";
      const directory = bare.replace(/\/+$/, "");
      return directories.has(directory) ? `${directory}/**` : bare;
    };
    const matcher = (list) => (list.length ? picomatch(list, { dot }) : () => false);
    const wanted = matcher(patterns.filter((p) => !p.startsWith("!")).map(clean));
    const refused = matcher(patterns.filter((p) => p.startsWith("!")).map((p) => clean(p.slice(1))));
    return entries.filter((entry) => {
      const path = entry.replace(/\/$/, "");
      return wanted(path) && !refused(path);
    });
  },
  parseRepoUrl: ({ url }) => parseRepoUrl(url),
  /** The entities that a catalog file declares. */
  entities: ({ text }) => yaml.parseAllDocuments(text).filter((d) => !d.errors.length).map((d) => d.toJSON())
    .filter((entity) => entity?.kind && entity.metadata?.name)
    .map(({ kind, metadata, spec }) => ({ kind: String(kind), name: String(metadata.name), namespace: metadata.namespace, targets: [spec?.target ?? [], spec?.targets ?? []].flat().map(String) })),
  catalogFile({ source }) {
    const { entity } = input();
    const annotations = { ...entity.metadata?.annotations, "backstage.io/source-template": source };
    return yaml.stringify({ ...entity, metadata: { ...entity.metadata, annotations } });
  },
  written() {
    const { content, preserveFormatting } = input();
    if (!preserveFormatting) return content;
    try {
      return JSON.stringify(JSON.parse(content), null, 2);
    } catch {
      return content;
    }
  },
  parse({ text }) {
    const { parser } = input();
    emit("content", parser ? parsers[parser](text) : text);
  },
  serialize({ format }) {
    const { data, options, replacer, space } = input();
    emit("serialized", format === "yaml" ? yaml.stringify(data, options) : JSON.stringify(data, replacer?.length ? replacer : null, space));
  },
  mergeYaml({ text }) {
    const { content, mergeArrays, options, useDocumentIncludingField } = input();
    return mergeYaml(text, typeof content === "string" ? yaml.parse(content) : content, { mergeArrays, options, field: useDocumentIncludingField });
  },
  mergeJson({ text, space }) {
    const { content, mergeArrays } = input();
    return JSON.stringify(merge(text === undefined ? {} : yaml.parse(text), typeof content === "string" ? JSON.parse(content) : content, mergeArrays ? union : take), null, space);
  },
  replace: ({ text, find, regex, by }) => text.replaceAll(regex ? new RegExp(find, "g") : find, by),
  async jsonata({ text, format }) {
    const { expression, data, as, options, loadAll, replacer, space } = input();
    const source = format === "json" ? JSON.parse(text) : format === "yaml" ? parsers[loadAll ? "multiyaml" : "yaml"](text) : data;
    const result = plain(await jsonata(expression).evaluate(source));
    if (!format || as === "object") emit("result", result);
    else emit("result", format === "yaml" ? yaml.stringify(result, options) : JSON.stringify(result, replacer, space));
  },
};

globalThis.engine = async (name, input) => {
  try {
    const value = await calls[name](JSON.parse(input));
    return JSON.stringify({ value });
  } catch (error) {
    return JSON.stringify({ error: String(error?.message ?? error) });
  }
};
