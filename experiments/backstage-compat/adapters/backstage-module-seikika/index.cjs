// A Backstage backend module that runs Seikika connectors as Backstage entity providers.
//
// Any Seikika connector, in any language, becomes a Backstage catalog source without a Backstage
// plugin of its own: Backstage starts it, sends one `resync` over the connector protocol
// (extensions/connectors/v1.md) and applies what it reports. Only Backstage's two stable seams
// are used: EntityProvider (unchanged since 2022 apart from `refresh`) and the
// catalogProcessingExtensionPoint (docs/design/backstage-compatibility.md §6.2).
//
// app-config.yaml:
//   catalog:
//     providers:
//       seikika:
//         repos:                          # one provider per key
//           command: [seikika-connector-git-files]
//           config: {org: acme, root: /src, splitKinds: true}
//           kinds: [component, api]
//           mapping: catalog-info         # catalog-info | seikika-publication | resource
//           entityKinds: [Service]        # seikika-publication only: the kinds to keep
//           frequency: 60                 # seconds
//
// A full mutation is applied only when every requested kind sent `snapshot_complete` and the
// command succeeded: Backstage then deletes what the source no longer reports. Otherwise the
// records are applied as a delta that removes nothing, which is the protocol's rule that a scan
// without its marker never causes a delete.
const { spawn } = require('node:child_process');
const readline = require('node:readline');
const { createBackendModule, coreServices } = require('@backstage/backend-plugin-api');
const { catalogProcessingExtensionPoint } = require('@backstage/plugin-catalog-node');

const NAME = /[^a-zA-Z0-9\-_.]+/g;
const entityName = s => s.replace(NAME, '-').replace(/^[-_.]+|[-_.]+$/g, '').slice(0, 63);

const MAPPINGS = {
  // git-files: the record's content is already a Backstage entity.
  'catalog-info': rec => (rec.data.content?.kind ? rec.data.content : null),
  // seikika-publication: a scored entity becomes a Component with its levels as annotations.
  // `entityKinds` (optional) keeps only those Seikika kinds, leaving out Seikika's own meta
  // entities (scorecards, rules, connectors) that a publication also carries.
  'seikika-publication': (rec, cfg) => {
    const d = rec.data;
    if (cfg.entityKinds ? !cfg.entityKinds.includes(d.kind) : ['Group', 'User'].includes(d.kind)) return null;
    const name = entityName(d.id.split(':').slice(1).join('-'));
    const owner = (d.fields.team ?? d.fields.owner ?? 'unknown').toString().replace(/^group:/, '');
    const annotations = { 'seikika.com/entity': d.id, 'seikika.com/source-path': d.path };
    for (const [card, s] of Object.entries(d.scores ?? {})) {
      annotations[`seikika.com/level-${card}`] = s.level ?? 'none';
    }
    return { apiVersion: 'backstage.io/v1alpha1', kind: 'Component',
      metadata: { name, title: d.fields.title ?? d.id, annotations,
        tags: [entityName(d.portal ?? 'seikika').toLowerCase()] },
      spec: { type: (d.kind ?? 'service').toLowerCase(), lifecycle: 'production', owner: entityName(owner) } };
  },
  // Anything else: a Resource that names the record.
  resource: rec => ({ apiVersion: 'backstage.io/v1alpha1', kind: 'Resource',
    metadata: { name: entityName(rec.externalId.split(':').slice(1).join('-')),
      annotations: { 'seikika.com/external-id': rec.externalId } },
    spec: { type: rec.kind, owner: 'unknown' } }),
};

/** One resync over stdio: register, command, records, markers, completion. */
function resync(command, config, kinds, logger) {
  return new Promise((resolve, reject) => {
    const child = spawn(command[0], command.slice(1), {
      stdio: ['pipe', 'pipe', 'pipe'],
      env: { PATH: process.env.PATH, HOME: process.env.HOME,
        SEIKIKA_CONNECTOR_CONFIG: JSON.stringify(config), SEIKIKA_CONNECTOR_PROTOCOL: 'v1' },
    });
    const id = `cmd_backstage${Date.now()}`;
    const out = { records: [], markers: new Set(), status: null, errors: [] };
    const timer = setTimeout(() => child.kill('SIGKILL'), 120_000);
    child.stderr.on('data', b => logger.debug(b.toString().trim()));
    // A connector that exits before reading its command must not crash the backend (EPIPE).
    child.stdin.on('error', e => logger.warn(`seikika connector stdin: ${e.message}`));
    readline.createInterface({ input: child.stdout }).on('line', line => {
      let msg;
      try { msg = JSON.parse(line); } catch { return; }
      if (msg.type === 'register') {
        child.stdin.write(JSON.stringify({ type: 'command', command_id: id, command: 'resync', kinds }) + '\n');
      } else if (msg.command_id === id && msg.type === 'record') {
        out.records.push(msg);
      } else if (msg.command_id === id && msg.type === 'snapshot_complete') {
        out.markers.add(msg.kind);
      } else if (msg.command_id === id && msg.type === 'complete') {
        out.status = msg.status;
        out.errors = msg.errors ?? [];
        child.stdin.end();
      }
    });
    child.on('error', reject);
    child.on('close', code => { clearTimeout(timer); resolve({ ...out, exit: code }); });
  });
}

class SeikikaConnectorProvider {
  constructor(id, cfg, logger) {
    this.id = id;
    this.cfg = cfg;
    this.logger = logger;
    this.map = MAPPINGS[cfg.mapping ?? 'resource'];
    if (!this.map) throw new Error(`seikika provider ${id}: unknown mapping ${cfg.mapping}`);
  }

  getProviderName() {
    return `seikika-connector:${this.id}`;
  }

  async connect(connection) {
    this.connection = connection;
  }

  async run() {
    const { command, config = {}, kinds } = this.cfg;
    const result = await resync(command, config, kinds, this.logger);
    const location = `seikika-connector:${this.id}`;
    const entities = result.records.map(r => this.map(r, this.cfg)).filter(Boolean).map(entity => ({
      locationKey: location,
      entity: { ...entity, metadata: { ...entity.metadata, annotations: {
        ...entity.metadata.annotations,
        'backstage.io/managed-by-location': location,
        'backstage.io/managed-by-origin-location': location } } },
    }));
    const complete = result.status === 'succeeded' && kinds.every(k => result.markers.has(k));
    if (complete) {
      await this.connection.applyMutation({ type: 'full', entities });
    } else {
      await this.connection.applyMutation({ type: 'delta', added: entities, removed: [] });
    }
    this.logger.info(`${this.getProviderName()}: ${entities.length} entities, ` +
      `${complete ? 'full' : 'delta (incomplete scan: nothing removed)'}`);
    return { entities: entities.length, complete };
  }
}

module.exports = createBackendModule({
  pluginId: 'catalog',
  moduleId: 'seikika-connectors',
  register(env) {
    env.registerInit({
      deps: { catalog: catalogProcessingExtensionPoint, config: coreServices.rootConfig,
        logger: coreServices.logger, scheduler: coreServices.scheduler },
      async init({ catalog, config, logger, scheduler }) {
        const root = config.getOptionalConfig('catalog.providers.seikika');
        for (const id of root?.keys() ?? []) {
          const cfg = root.getConfig(id).get();
          const provider = new SeikikaConnectorProvider(id, cfg, logger);
          catalog.addEntityProvider(provider);
          await scheduler.scheduleTask({
            id: `seikika-connector:${id}`,
            frequency: { seconds: cfg.frequency ?? 60 },
            timeout: { minutes: 2 },
            initialDelay: { seconds: 1 },
            fn: () => provider.run(),
          });
        }
      },
    });
  },
});
