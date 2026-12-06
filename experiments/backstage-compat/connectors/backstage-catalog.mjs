#!/usr/bin/env node
// A Seikika connector that reads one Backstage deployment through its stable catalog REST API
// (GET /api/catalog/entities/by-query and /entities/by-name), not through Backstage's plugin API.
// Declare it once per deployment: each manifest entry is its own source, with its own snapshot,
// freshness and precedence label (docs/design/backstage-compatibility.md §4).
//
// SEIKIKA_CONNECTOR_CONFIG: {"deployment": "acme", "url": "http://…:7007", "token": "…",
//                            "kinds": ["component", "api", "system", "group", "user"]}
//
// One record kind per Backstage kind, lower-cased. externalId: backstage:<deployment>/<ns>/<name>.
// data: the entity envelope as Backstage serves it, plus `deployment`, `ref` and parsed relation
// targets, so a mapping never has to parse an entity ref in CEL; a Group adds `memberEmails`.
import { serve, ConnectorError } from '../../../extensions/connectors/node/index.mjs';

const config = JSON.parse(process.env.SEIKIKA_CONNECTOR_CONFIG ?? '{}');
const { deployment, url, token } = config;
const kinds = config.kinds ?? ['component', 'api', 'system', 'group', 'user', 'domain', 'resource'];
if (!/^[a-z0-9-]+$/.test(deployment ?? '') || !url) {
  throw new Error('config needs deployment (lower-case slug) and url');
}

/** `kind:namespace/name` with Backstage's defaults, parsed. */
export function parseRef(ref, defaultKind) {
  const m = /^(?:([^:]+):)?(?:([^/]+)\/)?(.+)$/.exec(ref);
  return { kind: (m[1] ?? defaultKind ?? '').toLowerCase(), namespace: (m[2] ?? 'default').toLowerCase(),
    name: m[3].toLowerCase() };
}

async function get(path) {
  const res = await fetch(new URL(path, url), {
    headers: token ? { Authorization: `Bearer ${token}` } : {},
    signal: AbortSignal.timeout(15_000),
  });
  if (res.status === 404) return null;
  // Name the deployment and the status only: never the URL's credentials or the body.
  if (!res.ok) throw new ConnectorError('upstream', `${deployment}: Backstage answered HTTP ${res.status}`);
  return res.json();
}

function record(entity) {
  const namespace = (entity.metadata.namespace ?? 'default').toLowerCase();
  const name = entity.metadata.name.toLowerCase();
  const kind = entity.kind.toLowerCase();
  const relations = (entity.relations ?? []).map(r => ({ type: r.type, targetRef: r.targetRef,
    target: parseRef(r.targetRef) }));
  return [`backstage:${deployment}/${namespace}/${name}`,
    { deployment, ref: `${kind}:${namespace}/${name}`, namespace, name, ...entity, relations }];
}

async function* entities(kind) {
  let cursor;
  do {
    const q = cursor ? `cursor=${encodeURIComponent(cursor)}` : `filter=kind=${kind}`;
    const page = await get(`/api/catalog/entities/by-query?limit=200&${q}`);
    if (!page) throw new ConnectorError('upstream', `${deployment}: no catalog API`);
    yield* page.items;
    cursor = page.pageInfo?.nextCursor;
  } while (cursor);
}

/** User ref → email, so a group's members can be matched to people across deployments. A ref
 * dereferenced inside the source system, as the GitHub connector resolves team members. */
async function emails() {
  const out = new Map();
  for await (const u of entities('user')) {
    const email = u.spec?.profile?.email;
    if (email) out.set(`user:${(u.metadata.namespace ?? 'default').toLowerCase()}/${u.metadata.name.toLowerCase()}`, email.toLowerCase());
  }
  return out;
}

function withMembers([id, data], byRef) {
  if (data.kind !== 'Group') return [id, data];
  const members = data.relations.filter(r => r.type === 'hasMember')
    .map(r => byRef.get(r.targetRef.toLowerCase())).filter(Boolean).sort();
  return [id, { ...data, memberEmails: members }];
}

async function* scan(kind) {
  const byRef = kind === 'group' ? await emails() : null;
  for await (const entity of entities(kind)) yield withMembers(record(entity), byRef);
}

async function lookup(kind, externalId) {
  const m = /^backstage:([^/]+)\/([^/]+)\/(.+)$/.exec(externalId);
  if (!m || m[1] !== deployment) return null;
  const entity = await get(`/api/catalog/entities/by-name/${kind}/${encodeURIComponent(m[2])}/${encodeURIComponent(m[3])}`);
  return entity ? withMembers(record(entity), kind === 'group' ? await emails() : null)[1] : null;
}

await serve({
  name: 'backstage-catalog',
  version: '0.1.0',
  kinds: Object.fromEntries(kinds.map(kind => [kind, {
    scan: () => scan(kind),
    lookup: id => lookup(kind, id),
  }])),
});
