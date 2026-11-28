import { ConnectorError, serve, type Data } from './index.mjs';

function readConfig() {
  try {
    return JSON.parse(process.env.SEIKIKA_CONNECTOR_CONFIG ?? '{}');
  } catch {
    throw new Error('invalid SEIKIKA_CONNECTOR_CONFIG');
  }
}

const config = readConfig();
if (typeof config?.url !== 'string' || !URL.canParse(config.url)) throw new Error('expected a Grafana base URL');
const base = new URL(config.url);
const uid: string = config.uid;
if (!['http:', 'https:'].includes(base.protocol) || base.username || base.password ||
    base.search || base.hash || typeof uid !== 'string' || !/^[a-zA-Z0-9_-]{1,40}$/.test(uid)) {
  throw new Error('expected a Grafana base URL and dashboard UID');
}
const externalId = 'grafana:' + uid;
const endpoint = base.href.replace(/\/$/, '') + '/api/dashboards/uid/' + uid;

async function lookup(id: string): Promise<Data | null> {
  if (id !== externalId) return null;
  const response = await fetch(endpoint, { redirect: 'manual', signal: AbortSignal.timeout(5000) });
  if (response.status !== 200) {
    await response.body?.cancel();
    if (response.status === 404) return null;
    throw new ConnectorError('upstream', 'Grafana returned HTTP ' + response.status);
  }
  const { dashboard } = await response.json();
  if (dashboard?.uid !== uid || typeof dashboard.title !== 'string') {
    throw new ConnectorError('upstream', 'invalid Grafana dashboard');
  }
  return { uid, title: dashboard.title };
}

async function* scan(): AsyncGenerator<readonly [string, Data]> {
  const data = await lookup(externalId);
  if (data !== null) yield [externalId, data];
}

await serve({
  name: 'grafana-dashboards',
  version: '0.1.0',
  kinds: { dashboard: { scan, lookup } },
});
