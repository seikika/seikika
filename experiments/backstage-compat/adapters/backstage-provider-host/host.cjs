#!/usr/bin/env node
// Runs Backstage catalog modules, unmodified, as one Seikika connector.
//
// The modules are added to a real Backstage backend (createBackend, the public backend API), next
// to a stand-in `catalog` plugin that offers the real catalogProcessingExtensionPoint. Each
// EntityProvider a module registers is captured, and so is each task it schedules: the scheduler
// service is replaced, so a provider reads only when Seikika sends `resync` (Seikika's freshness
// policies own the schedule). What a provider applies becomes connector records:
//
//   applyMutation({type: 'full'})  → records, then snapshot_complete for each kind it covers
//   applyMutation({type: 'delta'}) → records and deletes (inside a command, or `open`ed outside one)
//
// SEIKIKA_CONNECTOR_CONFIG: {"name": "puppetdb", "modules": ["@backstage/plugin-catalog-backend-module-puppetdb"],
//   "appConfig": {"catalog": {"providers": {"puppetdb": {"baseUrl": "http://…"}}}},
//   "kinds": {"Resource": "resource"}}
// externalId: <name>:<record kind>:<namespace>/<entity name>; data: the entity, as the provider built it.
//
// Not hosted: catalog processors (Location entities are reported as `location` records only when
// mapped in `kinds`; reading the files they point at is git-files' job), and
// EntityProviderConnection.refresh, which asks the catalog, not the provider, to re-process.
const protocolWrite = process.stdout.write.bind(process.stdout);
// Backstage logs to stdout; the protocol owns it. Everything else goes to stderr.
process.stdout.write = process.stderr.write.bind(process.stderr);
const send = message => protocolWrite(JSON.stringify(message) + '\n');

const readline = require('node:readline');
const { createBackend } = require('@backstage/backend-defaults');
const { createBackendPlugin, createServiceFactory, coreServices } = require('@backstage/backend-plugin-api');
const { catalogProcessingExtensionPoint } = require('@backstage/plugin-catalog-node');
const { ConfigReader } = require('@backstage/config');

const cfg = JSON.parse(process.env.SEIKIKA_CONNECTOR_CONFIG ?? '{}');
const name = cfg.name ?? 'backstage';
const kinds = cfg.kinds ?? {};
const recordKinds = [...new Set(Object.values(kinds))].sort();

const providers = [];
const tasks = new Map();
let current = null; // the command a provider's mutation answers
let features = [];
let opened = 0;

function ref(entity) {
  const kind = kinds[entity.kind];
  if (!kind) return null;
  const ns = (entity.metadata.namespace ?? 'default').toLowerCase();
  return { kind, externalId: `${name}:${kind}:${ns}/${entity.metadata.name.toLowerCase()}` };
}

function fromRef(entityRef) {
  const m = /^([^:]+):(?:([^/]+)\/)?(.+)$/.exec(entityRef);
  return m && ref({ kind: Object.keys(kinds).find(k => k.toLowerCase() === m[1].toLowerCase()) ?? m[1],
    metadata: { namespace: m[2], name: m[3] } });
}

function emit(mutation, commandId) {
  const tag = commandId ? { command_id: commandId } : {};
  const added = mutation.type === 'full' ? mutation.entities : mutation.added;
  let records = 0;
  for (const { entity, locationKey } of added) {
    const r = ref(entity);
    if (!r) continue;
    send({ type: 'record', ...tag, kind: r.kind, externalId: r.externalId, data: { ...entity, locationKey: locationKey ?? null } });
    records++;
  }
  for (const removed of mutation.type === 'delta' ? mutation.removed : []) {
    const r = removed.entity ? ref(removed.entity) : fromRef(removed.entityRef);
    if (r) send({ type: 'delete', ...tag, kind: r.kind, externalId: r.externalId });
  }
  return records;
}

const connection = provider => ({
  async applyMutation(mutation) {
    if (current) {
      current.records += emit(mutation, current.id);
      if (mutation.type === 'full') current.full.add(provider);
      return;
    }
    // A provider that pushes on its own (events, webhooks): open a command for it.
    if (!features.includes('open')) return;
    const id = `cmd_provider${++opened}`;
    send({ type: 'open', command_id: id, command: 'refresh', kinds: recordKinds });
    const records = emit(mutation, id);
    send({ type: 'complete', command_id: id, status: 'succeeded', counts: { records, not_found: 0 } });
  },
  async refresh() {},
});

const catalogStandIn = createBackendPlugin({
  pluginId: 'catalog',
  register(env) {
    env.registerExtensionPoint(catalogProcessingExtensionPoint, {
      addEntityProvider: (...ps) => providers.push(...ps.flat()),
      addProcessor: () => {},
      addPlaceholderResolver: () => {},
      setOnProcessingErrorHandler: () => {},
    });
    env.registerInit({ deps: {}, async init() {
      for (const p of providers) await p.connect(connection(p));
    } });
  },
});

const scheduler = {
  createScheduledTaskRunner: () => ({ run: async ({ id, fn }) => { tasks.set(id, fn); } }),
  scheduleTask: async ({ id, fn }) => { tasks.set(id, fn); },
  triggerTask: async id => tasks.get(id)?.(),
  cancelTask: async () => {},
  getScheduledTasks: async () => [...tasks.keys()].map(id => ({ id, scope: 'local', settings: {} })),
};

async function start() {
  const backend = createBackend();
  backend.add(createServiceFactory({ service: coreServices.rootConfig, deps: {},
    factory: () => new ConfigReader({ backend: { baseUrl: 'http://127.0.0.1', listen: { port: 0, host: '127.0.0.1' },
      database: { client: 'better-sqlite3', connection: ':memory:' } }, ...cfg.appConfig }) }));
  backend.add(createServiceFactory({ service: coreServices.scheduler, deps: {}, factory: () => scheduler }));
  backend.add(catalogStandIn);
  for (const m of cfg.modules ?? []) backend.add(require(m));
  await backend.start();
}

async function resync(command) {
  current = { id: command.command_id, records: 0, full: new Set() };
  const errors = [];
  for (const [id, fn] of tasks) {
    try {
      await fn();
    } catch (e) {
      errors.push({ code: 'upstream', message: `${id}: ${e.message}`.slice(0, 300) });
    }
  }
  const { records, full } = current;
  current = null;
  // A kind is complete only when every provider applied a full mutation without failing.
  // No provider at all (a missing or misspelt config key) is a failure, not an empty catalog.
  if (!providers.length) errors.push({ code: 'config', message: 'no entity provider registered; check appConfig' });
  if (!errors.length && full.size === providers.length) {
    for (const kind of command.kinds) send({ type: 'snapshot_complete', command_id: command.command_id, kind });
  }
  send({ type: 'complete', command_id: command.command_id, status: errors.length ? 'failed' : 'succeeded',
    counts: { records, not_found: 0 }, ...(errors.length ? { errors } : {}) });
}

send({ type: 'register', connector: 'backstage-provider-host', version: '0.1.0', instance: `${name}-${process.pid}`,
  capabilities: { resync: recordKinds, max_concurrency: 1 } });
const ready = start();
ready.catch(e => console.error(`backstage-provider-host: backend failed to start: ${e.message}`));
let queue = Promise.resolve();
readline.createInterface({ input: process.stdin }).on('line', line => {
  let msg;
  try { msg = JSON.parse(line); } catch { return; }
  if (msg.type === 'welcome') features = msg.features ?? [];
  if (msg.type !== 'command' || msg.command === 'cancel' || typeof msg.command_id !== 'string') return;
  queue = queue.then(async () => {
    send({ type: 'ack', command_id: msg.command_id });
    try {
      await ready;
      if (msg.deadline && Date.parse(msg.deadline) <= Date.now()) {
        send({ type: 'complete', command_id: msg.command_id, status: 'cancelled', counts: { records: 0, not_found: 0 },
          errors: [{ code: 'deadline_exceeded', message: 'command deadline elapsed before reading' }] });
        return;
      }
      if (msg.command !== 'resync' || !Array.isArray(msg.kinds) || msg.kinds.some(k => !recordKinds.includes(k))) {
        throw Object.assign(new Error('unsupported command or kind'), { code: 'unsupported' });
      }
      await resync(msg);
    } catch (e) {
      current = null;
      send({ type: 'complete', command_id: msg.command_id, status: 'failed', counts: { records: 0, not_found: 0 },
        errors: [{ code: e.code ?? 'source', message: String(e.message).slice(0, 300) }] });
    }
  });
}).on('close', () => queue.then(() => process.exit(0)));
