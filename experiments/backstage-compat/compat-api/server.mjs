#!/usr/bin/env node
// Backstage's Catalog REST API, answered from a Seikika portal (a proof of concept).
//
// Point a Backstage frontend, `@backstage/catalog-client` or any script written against
// /api/catalog at this process and it reads the Seikika portal instead: same paths, same entity
// envelope, same filter grammar, cursors and facets (docs/design/backstage-compatibility.md §7).
// It holds no credentials of its own: the caller's Authorization header is forwarded, so the
// portal's own authorization decides what each caller sees.
//
//   SEIKIKA_URL=http://127.0.0.1:8080 PORT=7007 node server.mjs
//   (SEIKIKA_AS=<user> on a dev portal, which signs in by header instead of a token)
//
// Read paths: GET /entities, /entities/by-query, /entities/by-name/:kind/:ns/:name[/ancestry],
// /entities/by-uid/:uid, /entity-facets; POST /entities/by-refs. POST /refresh asks the portal's
// connectors to re-read the entity. Writes (locations, deletes, validate) and the predicate API
// (POST /entities/by-query) answer 501: the portal's sources are where catalog data is written.
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';

const PORTAL = process.env.SEIKIKA_URL ?? 'http://127.0.0.1:8080';
const PORT = Number(process.env.PORT ?? 7007);
const KNOWN = new Set(['Component', 'API', 'System', 'Domain', 'Resource', 'Group', 'User', 'Location']);
// Seikika relation (field or declared relation) → Backstage relation type and its inverse.
const RELATIONS = {
  owner: ['ownedBy', 'ownerOf'], system: ['partOf', 'hasPart'], domain: ['partOf', 'hasPart'],
  consumesApi: ['consumesApi', 'apiConsumedBy'], providesApi: ['providesApi', 'apiProvidedBy'],
  dependsOn: ['dependsOn', 'dependencyOf'], parent: ['childOf', 'parentOf'],
};
// Backstage namespaces are [a-z0-9] runs separated by `-`; names also allow `_` and `.`.
const namespaceOf = s => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 63) || 'default';
const sanitize = s => s.replace(/[^A-Za-z0-9\-_.]+/g, '-').replace(/^[-_.]+|[-_.]+$/g, '').slice(0, 63) || 'x';
const hash = v => createHash('sha256').update(typeof v === 'string' ? v : JSON.stringify(v)).digest('hex');
const uuid = id => { const h = hash(id); return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20, 32)}`; };

async function portal(path, auth, init = {}) {
  const headers = { ...(auth ? { Authorization: auth } : {}),
    ...(!auth && process.env.SEIKIKA_AS ? { 'x-seikika-user': process.env.SEIKIKA_AS } : {}),
    ...(init.body ? { 'Content-Type': 'application/json' } : {}) };
  const res = await fetch(new URL(path, PORTAL), { ...init, headers, signal: AbortSignal.timeout(20_000) });
  if (!res.ok) throw Object.assign(new Error(`portal answered HTTP ${res.status}`), { status: res.status });
  return res.json();
}

// ---- the catalog as one caller sees it, rebuilt when the portal's snapshot changes ------------
const views = new Map();

async function view(auth) {
  const { snapshot } = await portal('/v1/snapshot', auth);
  const key = hash(`${auth ?? ''}|${snapshot}`);
  if (views.get(key)) return views.get(key);
  const raw = [];
  let cursor;
  do {
    const page = await portal(`/v1/entities?limit=500${cursor ? `&cursor=${encodeURIComponent(cursor)}` : ''}`, auth);
    for (const item of page.items) raw.push(await portal(`/v1/entities/${encodeURIComponent(item.id)}`, auth));
    cursor = page.next_cursor;
  } while (cursor);
  const refOf = new Map(raw.map(e => [e.id, ref(e)]));
  const loginOf = new Map(raw.filter(e => e.kind === 'User').map(e => [e.id.slice('user:'.length), refOf.get(e.id)]));
  const entities = raw.map(e => toBackstage(e, raw, refOf, loginOf, snapshot));
  const out = { snapshot, entities, byRef: new Map(entities.map(e => [refString(e), e])),
    byUid: new Map(entities.map(e => [e.metadata.uid, e])), refOf };
  views.clear();
  views.set(key, out);
  return out;
}

function ref(e) {
  const rest = e.id.slice(e.id.indexOf(':') + 1);
  const slash = rest.lastIndexOf('/');
  return { kind: e.kind, namespace: slash > 0 ? namespaceOf(rest.slice(0, slash)) : 'default',
    name: sanitize(slash > 0 ? rest.slice(slash + 1) : rest) };
}
const refString = e => `${e.kind}:${e.metadata.namespace}/${e.metadata.name}`.toLowerCase();
const target = r => `${r.kind}:${r.namespace}/${r.name}`.toLowerCase();

function toBackstage(e, all, refOf, loginOf, snapshot) {
  const r = refOf.get(e.id);
  const f = { ...e.fields };
  const asRef = v => (typeof v === 'string' && refOf.has(v) ? target(refOf.get(v)) : v);
  const spec = {};
  for (const [k, v] of Object.entries(f)) {
    if (k === 'title' || k === 'description') continue;
    spec[k] = Array.isArray(v) ? v.map(asRef) : asRef(v);
  }
  const relations = [];
  for (const [rel, targets] of Object.entries(e.outbound ?? {})) {
    for (const t of targets) if (refOf.has(t)) relations.push({ type: RELATIONS[rel]?.[0] ?? rel, targetRef: target(refOf.get(t)) });
  }
  for (const [rel, sources] of Object.entries(e.inbound ?? {})) {
    for (const s of sources) if (refOf.has(s)) relations.push({ type: RELATIONS[rel]?.[1] ?? `${rel}By`, targetRef: target(refOf.get(s)) });
  }
  const defaulted = [];
  const need = (key, value) => { if (spec[key] === undefined || spec[key] === null) { spec[key] = value; defaulted.push(key); } };
  if (e.kind === 'Group') {
    const members = (f.members ?? []).map(l => loginOf.get(l)).filter(Boolean).map(target);
    spec.members = members;
    spec.profile = { displayName: f.title ?? r.name };
    spec.children = all.filter(g => g.kind === 'Group' && g.fields.parent === e.id).map(g => target(refOf.get(g.id)));
    delete spec.title;
    need('type', 'team');
    for (const m of members) relations.push({ type: 'hasMember', targetRef: m });
  } else if (e.kind === 'User') {
    const login = e.id.slice('user:'.length);
    const groups = all.filter(g => g.kind === 'Group' && (g.fields.members ?? []).includes(login)).map(g => target(refOf.get(g.id)));
    for (const k of Object.keys(spec)) delete spec[k];
    Object.assign(spec, { profile: { displayName: f.name ?? login, ...(f.email ? { email: f.email } : {}) }, memberOf: groups });
    for (const g of groups) relations.push({ type: 'memberOf', targetRef: g });
  } else if (['Component', 'API', 'Resource'].includes(e.kind)) {
    need('type', 'unknown');
    need('owner', 'unknown');
    if (e.kind !== 'Resource') need('lifecycle', 'unknown');
    if (e.kind === 'API') need('definition', 'unknown');
  } else if (e.kind === 'System' || e.kind === 'Domain') {
    need('owner', 'unknown');
  }
  const annotations = {
    'backstage.io/managed-by-location': `seikika:${PORTAL}`,
    'backstage.io/managed-by-origin-location': `seikika:${PORTAL}`,
    'seikika.com/id': e.id,
    'seikika.com/snapshot': snapshot,
  };
  for (const [k, src] of Object.entries(e.provenance ?? {})) annotations[`seikika.com/source.${k}`] = String(src);
  if (defaulted.length) annotations['seikika.com/defaulted'] = defaulted.join(',');
  const entity = {
    apiVersion: KNOWN.has(e.kind) ? 'backstage.io/v1alpha1' : 'seikika.com/v1alpha1',
    kind: e.kind,
    metadata: { name: r.name, namespace: r.namespace, uid: uuid(e.id),
      ...(f.title ? { title: String(f.title) } : {}), ...(f.description ? { description: String(f.description) } : {}),
      annotations },
    spec,
    relations: relations.sort((a, b) => (a.type + a.targetRef).localeCompare(b.type + b.targetRef)),
  };
  entity.metadata.etag = hash(entity).slice(0, 40);
  return entity;
}

// ---- Backstage's query language over the envelope ---------------------------------------------
function values(entity, key) {
  const k = key.toLowerCase();
  if (k.startsWith('relations.')) {
    const type = k.slice('relations.'.length);
    return entity.relations.filter(r => r.type.toLowerCase() === type).map(r => r.targetRef);
  }
  let cur = [entity];
  for (const part of key.split('.')) {
    cur = cur.flatMap(c => {
      if (c === null || typeof c !== 'object') return [];
      const hit = Object.keys(c).find(x => x.toLowerCase() === part.toLowerCase());
      return hit === undefined ? [] : [c[hit]];
    });
  }
  return cur.flatMap(v => (Array.isArray(v) ? v : [v])).filter(v => v !== null && typeof v !== 'object').map(String);
}

/** `filter` params: each is `key=value,key2,…` (AND); several params are OR. */
function parseFilters(list) {
  return list.map(f => f.split(',').filter(Boolean).map(term => {
    const eq = term.indexOf('=');
    return eq < 0 ? { key: term.trim() } : { key: term.slice(0, eq).trim(), value: term.slice(eq + 1).trim().toLowerCase() };
  }));
}
function matches(entity, filters) {
  return !filters.length || filters.some(all => all.every(({ key, value }) => {
    const vs = values(entity, key).map(v => v.toLowerCase());
    return value === undefined ? vs.length > 0 : vs.includes(value);
  }));
}
function project(entity, fields) {
  if (!fields?.length) return entity;
  const out = {};
  for (const path of fields) {
    const parts = path.split('.');
    let src = entity, dst = out;
    for (let i = 0; i < parts.length && src && typeof src === 'object' && parts[i] in src; i++) {
      if (i === parts.length - 1) dst[parts[i]] = src[parts[i]];
      else { dst[parts[i]] ??= {}; dst = dst[parts[i]]; src = src[parts[i]]; }
    }
  }
  return out;
}
const commaList = q => q.getAll('fields').flatMap(f => f.split(',')).filter(Boolean);

function order(list, orders) {
  return [...list].sort((a, b) => {
    for (const { field, desc } of orders) {
      const x = values(a, field)[0], y = values(b, field)[0];
      if (x === y) continue;
      if (x === undefined) return 1;   // GET /entities: entities without the field go last
      if (y === undefined) return -1;
      return (x.localeCompare(y)) * (desc ? -1 : 1);
    }
    return refString(a).localeCompare(refString(b));
  });
}

// ---- routes ------------------------------------------------------------------------------------
const json = (res, status, body) => {
  res.writeHead(status, { 'Content-Type': 'application/json' });
  res.end(JSON.stringify(body));
};
const notFound = (res, message) => json(res, 404, { error: { name: 'NotFoundError', message }, response: { statusCode: 404 } });

const inputError = message => Object.assign(new Error(message), { status: 400 });

async function body(req) {
  let s = '';
  for await (const c of req) {
    s += c;
    if (s.length > 1_000_000) throw inputError('request body over 1 MB');
  }
  try {
    return s ? JSON.parse(s) : {};
  } catch {
    throw inputError('request body is not JSON');
  }
}

async function handle(req, res) {
  const url = new URL(req.url, 'http://x');
  const path = url.pathname.replace(/^\/api\/catalog/, '');
  const q = url.searchParams;
  const auth = req.headers.authorization;
  if (path === '/healthz') return json(res, 200, { status: 'ok' });
  const v = await view(auth);
  const filters = parseFilters(q.getAll('filter'));

  if (req.method === 'GET' && path === '/entities') {
    const orders = q.getAll('order').map(o => { const [dir, field] = o.split(':'); return { field, desc: dir === 'desc' }; });
    let list = order(v.entities.filter(e => matches(e, filters)), orders);
    const offset = Number(q.get('offset') ?? 0);
    list = list.slice(offset, q.has('limit') ? offset + Number(q.get('limit')) : undefined);
    return json(res, 200, list.map(e => project(e, commaList(q))));
  }
  if (req.method === 'GET' && path === '/entities/by-query') {
    let state;
    if (q.has('cursor')) {
      try {
        state = JSON.parse(Buffer.from(q.get('cursor'), 'base64url').toString());
      } catch {
        throw inputError('malformed cursor');
      }
      if (!Array.isArray(state?.filter) || !Array.isArray(state.orderField) || !Number.isInteger(state.offset)) {
        throw inputError('malformed cursor');
      }
    } else {
      state = { filter: q.getAll('filter'), orderField: q.getAll('orderField'), offset: 0,
        term: q.get('fullTextFilterTerm') ?? '', termFields: (q.get('fullTextFilterFields') ?? '').split(',').filter(Boolean) };
    }
    const limit = Number(q.get('limit') ?? 20);
    const orders = state.orderField.map(o => { const [field, dir] = o.split(','); return { field, desc: dir === 'desc' }; });
    const hasOrder = orders.length > 0;
    let list = v.entities.filter(e => matches(e, parseFilters(state.filter)));
    // Since catalog-backend 3.7.0, by-query drops entities that lack an order field.
    if (hasOrder) list = list.filter(e => orders.every(o => values(e, o.field).length > 0));
    if (state.term) {
      const term = state.term.toLowerCase();
      const fields = state.termFields.length ? state.termFields : ['metadata.name', 'metadata.title'];
      list = list.filter(e => fields.some(f => values(e, f).some(x => x.toLowerCase().includes(term))));
    }
    list = order(list, orders);
    const page = list.slice(state.offset, state.offset + limit);
    const cursor = o => Buffer.from(JSON.stringify({ ...state, offset: o })).toString('base64url');
    return json(res, 200, { items: page.map(e => project(e, commaList(q))), totalItems: list.length,
      pageInfo: { ...(state.offset + limit < list.length ? { nextCursor: cursor(state.offset + limit) } : {}),
        ...(state.offset > 0 ? { prevCursor: cursor(Math.max(0, state.offset - limit)) } : {}) } });
  }
  if (req.method === 'POST' && path === '/entities/by-refs') {
    const { entityRefs = [], fields = [] } = await body(req);
    return json(res, 200, { items: entityRefs.map(r => {
      const e = v.byRef.get(r.toLowerCase());
      return e && matches(e, filters) ? project(e, fields) : null;
    }) });
  }
  let m = /^\/entities\/by-name\/([^/]+)\/([^/]+)\/([^/]+)(\/ancestry)?$/.exec(path);
  if (req.method === 'GET' && m) {
    const key = `${decodeURIComponent(m[1])}:${decodeURIComponent(m[2])}/${decodeURIComponent(m[3])}`.toLowerCase();
    const e = v.byRef.get(key);
    if (!e) return notFound(res, `No entity named '${key}' found`);
    if (m[4]) return json(res, 200, { rootEntityRef: key, items: [{ entity: e, parentEntityRefs: [] }] });
    return json(res, 200, e);
  }
  m = /^\/entities\/by-uid\/([^/]+)$/.exec(path);
  if (req.method === 'GET' && m) {
    const e = v.byUid.get(m[1]);
    return e ? json(res, 200, e) : notFound(res, `No entity with uid ${m[1]}`);
  }
  if (req.method === 'GET' && path === '/entity-facets') {
    const list = v.entities.filter(e => matches(e, filters));
    const facets = {};
    for (const facet of q.getAll('facet')) {
      const counts = new Map();
      for (const e of list) for (const val of new Set(values(e, facet))) counts.set(val, (counts.get(val) ?? 0) + 1);
      facets[facet] = [...counts].map(([value, count]) => ({ value, count })).sort((a, b) => b.count - a.count || a.value.localeCompare(b.value));
    }
    return json(res, 200, { facets });
  }
  if (req.method === 'POST' && path === '/refresh') {
    const { entityRef } = await body(req);
    const e = v.byRef.get(String(entityRef).toLowerCase());
    if (!e) return notFound(res, `No entity named '${entityRef}' found`);
    await portal(`/v1/entities/${encodeURIComponent(e.metadata.annotations['seikika.com/id'])}/refresh`, auth,
      { method: 'POST', body: '{}' });
    res.writeHead(200);
    return res.end();
  }
  return json(res, 501, { error: { name: 'NotImplementedError',
    message: `${req.method} ${path}: this catalog is read from Seikika; write to the portal's sources` } });
}

createServer((req, res) => {
  handle(req, res).catch(e => json(res, [400, 401, 403].includes(e.status) ? e.status : 502,
    { error: { name: e.status === 400 ? 'InputError' : 'Error', message: e.message } }));
}).listen(PORT, '127.0.0.1', () => console.error(`Backstage catalog API for ${PORTAL} on http://127.0.0.1:${PORT}/api/catalog`));
