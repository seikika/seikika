// Runs one template with one set of inputs through Backstage's scaffolder and records what it did.
//
// Real: the entity checks of the catalog, the router's validation, NunjucksWorkflowRunner, every filter,
// every action that only works in the workspace, the action input schemas, the tar reader and the
// .gitignore handling. Recorded instead of run: actions that reach outside (outside.mjs).
//
// Untrusted: template content is only parsed and rendered. run.mjs starts this in a namespace without a
// network and with a read-only file system.

import crypto from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { Contents } from "./listing.mjs";
import { generateInputs, makeHostType } from "./inputs.mjs";
import { makeOutside } from "./outside.mjs";
import { NeedsSource, Snapshots } from "./snapshots.mjs";
import { BACKSTAGE_TOKEN, TASK_ID, USER, USER_REF, USER_TOKEN, entityByRef, freeze, integrationsConfig, integrationsOf } from "./world.mjs";

const { values: args } = parseArgs({
  options: {
    corpus: { type: "string" },
    id: { type: "string" },
    set: { type: "string" },
    out: { type: "string" },
    src: { type: "string" },
    engine: { type: "string" },
    work: { type: "string" },
    // `allow` accepts inputs that an action does not declare, as releases before the zod schemas did.
    "unknown-inputs": { type: "string", default: "reject" },
    verbose: { type: "boolean", default: false },
  },
});

freeze(crypto);

const engine = createRequire(join(args.engine, "package.json"));
const backend = join(args.engine, "node_modules/@backstage/plugin-scaffolder-backend/dist");
const fromBackend = createRequire(join(backend, "index.cjs.js"));
const internal = (path) => fromBackend(join(backend, path));

const { ConfigReader } = fromBackend("@backstage/config");
const { ScmIntegrations, getGithubFileFetchUrl } = fromBackend("@backstage/integration");
const catalogModel = fromBackend("@backstage/catalog-model");
const backendApi = fromBackend("@backstage/backend-plugin-api");
const errors = fromBackend("@backstage/errors");
const jsonschema = fromBackend("jsonschema");
const yaml = fromBackend("yaml");
const fsExtra = fromBackend("fs-extra");
const node = fromBackend("@backstage/plugin-scaffolder-node");
const { templateEntityV1beta3Validator } = fromBackend("@backstage/plugin-scaffolder-common");
const { resolveParameterSteps } = fromBackend("@backstage/plugin-scaffolder-common/alpha");
const nodeDist = join(args.engine, "node_modules/@backstage/plugin-scaffolder-node/dist");
const { Git } = engine(join(nodeDist, "scm/git.cjs.js"));
const isomorphicGit = createRequire(join(nodeDist, "index.cjs.js"))("isomorphic-git");
const defaults = join(args.engine, "node_modules/@backstage/backend-defaults/dist/entrypoints/urlReader/lib");
const { DefaultReadTreeResponseFactory } = engine(join(defaults, "tree/ReadTreeResponseFactory.cjs.js"));
const { ReadUrlResponseFactory } = engine(join(defaults, "ReadUrlResponseFactory.cjs.js"));
const parseGitUrl = createRequire(join(defaults, "GithubUrlReader.cjs.js"))("git-url-parse");
const catalogBackend = engine("@backstage/plugin-catalog-backend");
const placeholders = engine(join(args.engine, "node_modules/@backstage/plugin-catalog-backend/dist/processors/PlaceholderProcessor.cjs.js"));
const { NunjucksWorkflowRunner } = internal("scaffolder/tasks/NunjucksWorkflowRunner.cjs.js");
const { getEntityBaseUrl } = internal("service/helpers.cjs.js");

const item = JSON.parse(readFileSync(args.corpus, "utf8")).find((t) => t.id === args.id);
const [owner, repository] = item.repo.split("/");
const location = `https://github.com/${item.repo}/blob/${item.ref}/${item.path}`;
const contents = new Contents(join(args.out, "contents"));
const snapshots = new Snapshots(args.src);
const missing = [];

const blank = () => ({
  id: item.id, set: args.set, half: item.half, repo: item.repo, ref: item.ref, path: item.path, doc: item.doc,
  status: "failed", error: null, inputs: null, secrets: null, integrations: [], sources: [],
  steps: [], operations: [], workspace: [], output: null, notes: [],
});
let result = blank();
const hostsNamed = [];

function finish(status, error) {
  result.status = status;
  if (error) result.error = String(error.message ?? error).replaceAll(args.work, "<work>").slice(0, 4000);
  // An action can hide the reader's error in its own, but a run without its source proves nothing.
  if (missing.length && status !== "ok") {
    result.status = "needs-source";
    result.missing = [...new Set(missing)].sort();
  }
  result.sources = [...snapshots.used.values()].sort((a, b) => (a.url < b.url ? -1 : 1));
  result.notes.push(...new Set(snapshots.notes));
  writeFileSync(join(args.out, "cases", `${item.id}.${args.set}.json`), `${JSON.stringify(result, null, 1)}\n`);
  process.exit(0);
}

const silent = { error() {}, warn() {}, info() {}, debug() {}, child: () => silent };
const logger = args.verbose ? { ...silent, error: console.error, warn: console.error, info: console.error, child: () => logger } : silent;

function makeReader(integrations, factory) {
  const locate = (url) => {
    const integration = integrations.byUrl(url);
    if (!integration)
      throw new errors.NotAllowedError(`Reading from '${url}' is not allowed. You may need to configure an integration for the target host, or add it to the configured list of allowed hosts at 'backend.reading.allow'`);
    return integration;
  };
  const guard = async (read) => {
    try {
      return await read();
    } catch (error) {
      if (error instanceof NeedsSource) missing.push(error.url);
      throw error;
    }
  };
  return {
    readTree: (url, options) => guard(async () => {
      if (locate(url).type !== "github" || new URL(url).host !== "github.com") throw new NeedsSource(url);
      const parsed = parseGitUrl(url);
      const { stream, commit } = snapshots.archive(url, parsed.owner, parsed.name, parsed.filepath);
      return factory.fromTarArchive({ stream, subpath: parsed.filepath, etag: commit, filter: options?.filter });
    }),
    readUrl: (url) => guard(async () => {
      const integration = locate(url);
      if (integration.type !== "github" || new URL(url).host !== "github.com") throw new NeedsSource(url);
      const request = getGithubFileFetchUrl(url, integration.config, { type: "token", token: "x" });
      const parsed = parseGitUrl(url);
      const content = snapshots.file(url, parsed.owner, parsed.name, parsed.filepath);
      if (content === undefined) throw new errors.NotFoundError(`Request failed for ${request}, 404 Not Found`);
      return ReadUrlResponseFactory.fromNodeJSReadable((await import("node:stream")).Readable.from([content]));
    }),
    search: async (url) => {
      throw new NeedsSource(url);
    },
  };
}

/** The template as the catalog would serve it: parsed, annotated, placeholders filled in, checked. */
async function loadEntity(reader, integrations) {
  const content = snapshots.file(location, owner, repository, item.path);
  if (!content) throw new NeedsSource(location);
  const documents = yaml.parseAllDocuments(content.toString("utf8"), { merge: false });
  const objects = documents.map((d) => ({ d, json: d.errors.length ? null : d.toJSON() })).filter(({ d, json }) => d.errors.length || (json && typeof json === "object" && !Array.isArray(json)));
  const chosen = objects[item.doc] ?? objects.find((o) => o.json?.kind === "Template");
  if (!chosen) throw new Error("entity: the file has no such document");
  if (chosen.d.errors.length) throw new Error(`entity: YAML error, ${chosen.d.errors[0]}`);
  const where = { type: "url", target: location };
  let entity = chosen.json;
  const processors = [
    new catalogBackend.PlaceholderProcessor({
      resolvers: { json: placeholders.jsonPlaceholderResolver, yaml: placeholders.yamlPlaceholderResolver, text: placeholders.textPlaceholderResolver },
      reader, integrations,
    }),
    new catalogBackend.AnnotateLocationEntityProcessor({ integrations }),
  ];
  for (const processor of processors) entity = await processor.preProcessEntity(entity, where, () => {}, where);
  try {
    entity = await catalogModel.EntityPolicies.allOf([
      new catalogModel.SchemaValidEntityPolicy(), new catalogModel.DefaultNamespaceEntityPolicy(),
      new catalogModel.NoForeignRootFieldsEntityPolicy(), new catalogModel.FieldFormatEntityPolicy(),
    ]).enforce(entity);
    if (!(await templateEntityV1beta3Validator.check(entity))) throw new Error("not a scaffolder.backstage.io/v1beta3 Template");
  } catch (error) {
    throw new Error(`entity: ${error.message}`);
  }
  return entity;
}

/** The same as validateParameterSteps in the scaffolder's router. */
function validateValues(template, values) {
  const parameters = [template.spec.parameters ?? []].flat();
  const resolved = resolveParameterSteps(values, parameters.map((schema) => ({ schema, when: schema.when })));
  for (const [index, schema] of parameters.entries()) {
    if (!resolved.visible[index]) continue;
    const checked = jsonschema.validate(values, schema);
    if (!checked.valid) return { problem: checked.errors.map((e) => e.stack).join("; ") };
  }
  return { values: resolved.values };
}

/** A catalog that holds synthetic entities and, for a location, what this run has published there. */
function makeCatalog(integrations, publications) {
  const read = (url) => {
    for (const { files = [], roots = [] } of [...publications].reverse())
      for (const root of roots) {
        if (!url.startsWith(root)) continue;
        const path = url.slice(root.length).replace(/^\/+/, "").replace(/[?&].*$/, "");
        const file = files.find((f) => f.path === path && f.sha256);
        if (file) return readFileSync(join(args.out, "contents", file.sha256), "utf8");
      }
    return undefined;
  };
  const entitiesAt = (url, seen = new Set()) => {
    const text = seen.has(url) ? undefined : read(url);
    seen.add(url);
    if (text === undefined) return [];
    const out = [];
    for (const document of yaml.parseAllDocuments(text)) {
      const entity = document.errors.length ? null : document.toJSON();
      if (!entity?.kind || !entity.metadata?.name) continue;
      out.push(entity);
      if (entity.kind === "Location")
        for (const target of [entity.spec?.target ?? [], entity.spec?.targets ?? []].flat())
          out.push(...entitiesAt(integrations.resolveUrl({ url: String(target), base: url }), seen));
    }
    return out;
  };
  return {
    addLocation: async ({ target, dryRun }) => ({ location: { id: "1", type: "url", target }, entities: dryRun ? entitiesAt(target) : [] }),
    getEntityByRef: async (ref) => entityByRef(typeof ref === "string" ? ref : catalogModel.stringifyEntityRef(ref)),
    getEntitiesByRefs: async ({ entityRefs }) => ({ items: entityRefs.map(entityByRef) }),
  };
}

async function realActions({ config, reader, integrations, catalog }) {
  const actions = [];
  const services = {
    "core.rootConfig": config, "core.urlReader": reader, "catalog-node": catalog, "core.logger": logger,
    "scaffolder.actions": { addActions: (...added) => actions.push(...added) },
    "core.discovery": { getBaseUrl: async (id) => `http://backstage.invalid/api/${id}` },
  };
  const modules = ["github", "gitlab", "azure", "bitbucket-cloud", "bitbucket-server", "gerrit", "gitea", "notifications"]
    .map((name) => `@backstage/plugin-scaffolder-backend-module-${name}`);
  const roadie = ["@roadiehq/scaffolder-backend-module-utils", "@roadiehq/scaffolder-backend-module-http-request"];
  for (const name of [...modules, ...roadie]) {
    const module = engine(name);
    const feature = [module.default, ...Object.values(module)].find((f) => typeof f?.getRegistrations === "function");
    for (const { init } of feature.getRegistrations()) {
      const unused = { addAutocompleteProvider() {} };
      await init.func(Object.fromEntries(Object.entries(init.deps).map(([name, { id }]) => [name, services[id] ?? unused])));
    }
  }
  const builtin = (path, create, options) => actions.push(internal(`scaffolder/actions/builtin/${path}.cjs.js`)[create](options));
  const reading = { reader, integrations };
  builtin("fetch/plain", "createFetchPlainAction", reading);
  builtin("fetch/plainFile", "createFetchPlainFileAction", reading);
  builtin("fetch/template", "createFetchTemplateAction", reading);
  builtin("fetch/templateFile", "createFetchTemplateFileAction", reading);
  builtin("debug/log", "createDebugLogAction");
  builtin("debug/wait", "createWaitAction");
  builtin("catalog/register", "createCatalogRegisterAction", { catalog, integrations });
  builtin("catalog/fetch", "createFetchCatalogEntityAction", { catalog });
  builtin("catalog/write", "createCatalogWriteAction");
  builtin("filesystem/delete", "createFilesystemDeleteAction");
  builtin("filesystem/rename", "createFilesystemRenameAction");
  builtin("filesystem/read", "createFilesystemReadDirAction");
  return new Map(actions.map((a) => [a.id, a]));
}

const json = (value) => (value === undefined ? undefined : JSON.parse(JSON.stringify(value)));
/** The task's own directory has another name on every machine. */
const portable = (value, workspace) => json(value === undefined ? undefined : JSON.parse(JSON.stringify(value).replaceAll(workspace, "<workspace>")));

/** Drop the ban on undeclared properties from an action's own schema, not from what is nested in it. */
function allowUnknown(schema) {
  if (!schema || typeof schema !== "object") return schema;
  const { additionalProperties, ...rest } = schema;
  if (additionalProperties !== undefined && additionalProperties !== false) rest.additionalProperties = additionalProperties;
  for (const keyword of ["anyOf", "oneOf", "allOf"]) if (rest[keyword]) rest[keyword] = rest[keyword].map(allowUnknown);
  return rest;
}

async function main() {
  result.integrations = integrationsOf(item.t.spec, hostsNamed);
  const work = join(args.work, "tasks");
  mkdirSync(work, { recursive: true });
  const config = new ConfigReader({ integrations: integrationsConfig(result.integrations), backend: { workingDirectory: args.work } });
  const integrations = ScmIntegrations.fromConfig(config);
  const reader = makeReader(integrations, DefaultReadTreeResponseFactory.create({ config }));

  let template;
  try {
    template = await loadEntity(reader, integrations);
  } catch (error) {
    if (error instanceof NeedsSource) missing.push(error.url);
    return finish("refused", error);
  }
  const generated = generateInputs(template.spec.parameters, {
    set: args.set,
    validate: (value, schema) => jsonschema.validate(value, schema),
    hostType: makeHostType(result.integrations),
  });
  if (!generated.ok) return finish("inputs-failed", `inputs: failed, ${generated.reason}`);
  result.inputs = generated.values;
  result.secrets = { USER_OAUTH_TOKEN: USER_TOKEN, ...generated.secrets, backstageToken: BACKSTAGE_TOKEN };
  let checked;
  try {
    checked = validateValues(template, json(generated.values));
  } catch (error) {
    return finish("refused", error);
  }
  if (checked.problem) return finish("refused", checked.problem);
  if (template.spec.secrets?.schema) {
    const secrets = jsonschema.validate(result.secrets, template.spec.secrets.schema);
    if (!secrets.valid) return finish("refused", `secrets: ${secrets.errors.map((e) => e.stack).join("; ")}`);
  }

  const publications = [];
  const catalog = makeCatalog(integrations, publications);
  const actions = await realActions({ config, reader, integrations, catalog });
  const temporary = mkdtempSync(join(args.work, "publish-"));
  const outside = makeOutside({ node, backendApi, Git, isomorphicGit, fs: fsExtra, integrations, contents, temporary });
  const recorded = new Set(["catalog:register", "catalog:register-multiple", "catalog:fetch"]);
  const inputs = new Map();
  let failedAt;

  const wrap = (id) => {
    const real = actions.get(id);
    const custom = !real;
    const reaches = custom || id in outside;
    return {
      ...real, id,
      schema: args["unknown-inputs"] === "allow" ? { ...real?.schema, input: allowUnknown(real?.schema?.input) } : real?.schema,
      handler: async (ctx) => {
        const input = portable(ctx.input, ctx.workspacePath);
        inputs.set(ctx.step.id, [...(inputs.get(ctx.step.id) ?? []), input]);
        const operation = { step: ctx.step.id, action: id, input };
        if (custom) operation.custom = true;
        if (reaches || recorded.has(id)) result.operations.push(operation);
        if (!reaches) {
          const wait = /wait|sleep/.test(id) && globalThis.setTimeout;
          if (wait) globalThis.setTimeout = (callback, _delay, ...rest) => wait(callback, 0, ...rest);
          try {
            return await real.handler(ctx);
          } finally {
            if (wait) globalThis.setTimeout = wait;
          }
        }
        const sent = custom ? {} : await outside[id](ctx);
        if (sent.files) operation.files = sent.files;
        if (sent.roots) publications.push(sent);
        for (const [name, value] of Object.entries(sent.output ?? {})) ctx.output(name, value);
        return undefined;
      },
    };
  };

  const steps = new Map();
  const { kind, metadata } = template;
  const spec = json({
    apiVersion: template.apiVersion,
    steps: template.spec.steps.map((step, index) => ({ ...step, id: step.id ?? `step-${index + 1}`, name: step.name ?? step.action })),
    output: template.spec.output ?? {},
    parameters: checked.values,
    user: { entity: USER, ref: USER_REF },
    templateInfo: {
      entityRef: catalogModel.stringifyEntityRef({ kind, name: metadata.name, namespace: metadata.namespace }),
      baseUrl: getEntityBaseUrl(template),
      entity: { metadata },
    },
  });
  result.templateInfo = { entityRef: spec.templateInfo.entityRef, baseUrl: spec.templateInfo.baseUrl };
  const task = {
    taskId: TASK_ID, spec, secrets: result.secrets, isDryRun: false, createdBy: USER_REF,
    cancelSignal: new AbortController().signal,
    getWorkspaceName: async () => TASK_ID,
    getInitiatorCredentials: async () => ({ principal: { type: "user", userEntityRef: USER_REF } }),
    emitLog: async (message, details) => {
      if (args.verbose) console.error(`[${details?.stepId ?? ""}] ${message}`);
      if (details?.stepId && details.status) {
        steps.set(details.stepId, details.status);
        if (details.status === "failed") failedAt ??= details.stepId;
      }
    },
  };

  const workspace = join(work, TASK_ID);
  const remove = fsExtra.remove;
  fsExtra.remove = async (path, ...rest) => {
    // The runner removes the workspace when it finishes, so this is its final state.
    if (path === workspace) result.workspace = contents.tree(workspace);
    return remove(path, ...rest);
  };
  const metric = { add() {}, record() {} };
  const runner = new NunjucksWorkflowRunner({
    actionRegistry: { get: async (id) => wrap(id), list: async () => new Map() },
    integrations, logger, config, workingDirectory: work,
    metrics: { createCounter: () => metric, createHistogram: () => metric },
    templateCapabilities: { filters: {}, globals: {} },
  });
  let failure;
  try {
    const { output } = await runner.execute(task);
    result.output = portable(output, workspace) ?? {};
  } catch (error) {
    failure = error;
  }
  fsExtra.remove = remove;
  // The operator has configured the hosts that a template publishes to. One that the template computes is
  // only known now, so run again with it.
  const host = (/No matching integration configuration for host (sample-[\w-]+|[\w-]+(?:\.[\w-]+)+(?::\d+)?),/.exec(failure?.message)
    ?? /Reading from 'https?:\/\/((?=[^/]*(?:gitlab|bitbucket|gitea))[\w-]+(?:\.[\w-]+)+(?::\d+)?)\//.exec(failure?.message))?.[1];
  if (host && !hostsNamed.includes(host) && hostsNamed.length < 3) {
    hostsNamed.push(host);
    result = blank();
    missing.length = 0;
    snapshots.used.clear();
    return main();
  }
  result.steps = spec.steps.map((step) => {
    const status = { completed: "run", skipped: "skipped", failed: "failed" }[steps.get(step.id)] ?? "not-reached";
    const seen = inputs.get(step.id);
    return { id: step.id, action: step.action, status, ...(seen ? { input: step.each === undefined ? seen[0] : seen } : {}) };
  });
  // The real action would have returned something, so this failure may be the stub's.
  if (failure && result.operations.some((o) => o.custom)) result.notes.push("failed after an action that is not installed here");
  // An address that inputs.mjs made up exists nowhere, so Backstage's refusal to read it says nothing.
  const invented = /Reading from '(https:\/\/example\.com\/[^']*)'/.exec(failure?.message)?.[1];
  if (invented) missing.push(invented);
  if (missing.length) return finish("needs-source", failure ?? "a source is missing");
  return failure ? finish("failed", `${failedAt ? `step ${failedAt}: ` : ""}${failure.message}`) : finish("ok");
}

if (!existsSync(join(args.out, "cases"))) mkdirSync(join(args.out, "cases"), { recursive: true });
await main();
