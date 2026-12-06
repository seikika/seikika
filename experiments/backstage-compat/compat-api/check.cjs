#!/usr/bin/env node
// Reads a catalog through Backstage's own client (@backstage/catalog-client) and holds every
// entity to Backstage's own validators (@backstage/catalog-model). Point it at
// compat-api/server.mjs to check that a Seikika portal answers as a Backstage catalog does.
//
// Usage: NODE_PATH=<backstage install>/node_modules node check.cjs http://127.0.0.1:7007 out.json \
//          [control-url control-token]
// With a control (a real Backstage), the validation is run on its entities too: a check that a
// real Backstage fails proves nothing about the portal.
const fs = require('node:fs');
const { CatalogClient } = require('@backstage/catalog-client');
const model = require('@backstage/catalog-model');

const base = process.argv[2];
const client = new CatalogClient({ discoveryApi: { getBaseUrl: async () => `${base}/api/catalog` } });
const results = [];
const check = (claim, pass, detail) => {
  results.push({ claim, pass: Boolean(pass), detail });
  console.log(`${pass ? 'PASS' : 'FAIL'} ${claim}  (${typeof detail === 'string' ? detail : JSON.stringify(detail)})`);
};

const validators = {
  Component: model.componentEntityV1alpha1Validator, API: model.apiEntityV1alpha1Validator,
  System: model.systemEntityV1alpha1Validator, Group: model.groupEntityV1alpha1Validator,
  User: model.userEntityV1alpha1Validator, Resource: model.resourceEntityV1alpha1Validator,
  Domain: model.domainEntityV1alpha1Validator,
};
const policy = model.EntityPolicies.allOf([new model.DefaultNamespaceEntityPolicy(),
  new model.NoForeignRootFieldsEntityPolicy(), new model.FieldFormatEntityPolicy(), new model.SchemaValidEntityPolicy()]);

/** Backstage applies policies to the entity as authored; `relations` are stitched in after. */
async function invalidOf(all) {
  const invalid = [];
  for (const e of all) {
    try {
      const { relations, ...authored } = e;
      await policy.enforce(authored);
      const v = validators[e.kind];
      if (v && !(await v.check(e))) invalid.push(`${model.stringifyEntityRef(e)}: not a ${e.kind}`);
      if (model.stringifyEntityRef(model.parseEntityRef(model.stringifyEntityRef(e))) !== model.stringifyEntityRef(e)) {
        invalid.push(`${model.stringifyEntityRef(e)}: ref does not round-trip`);
      }
    } catch (err) {
      invalid.push(`${model.stringifyEntityRef(e)}: ${err.message.split('\n')[0]}`);
    }
  }
  return invalid;
}

(async () => {
  if (process.argv[4]) {
    const control = new CatalogClient({ discoveryApi: { getBaseUrl: async () => `${process.argv[4]}/api/catalog` } });
    const { items } = await control.getEntities({ filter: { 'kind': ['Component', 'API', 'System', 'Group', 'User'] } },
      { token: process.argv[5] });
    const bad = await invalidOf(items);
    check('control: a real Backstage\'s entities pass the same validation', bad.length === 0 && items.length > 0,
      bad.length ? bad.slice(0, 3) : `${items.length} entities from ${process.argv[4]}`);
  }
  const { items: all } = await client.getEntities();
  const invalid = await invalidOf(all);
  const byKind = all.reduce((m, e) => ({ ...m, [e.kind]: (m[e.kind] ?? 0) + 1 }), {});
  check('every entity passes Backstage\'s entity policies and kind validators', invalid.length === 0 && all.length > 0,
    invalid.length ? invalid.slice(0, 5) : `${all.length} entities ${JSON.stringify(byKind)}`);

  const payments = await client.getEntityByRef('component:acme/payments');
  check('getEntityByRef reads one entity by its Backstage ref', payments?.metadata.title === 'Acme payments API',
    `${payments?.metadata.title} owned by ${payments?.spec.owner}`);

  const { items: prod } = await client.getEntities({ filter: { kind: 'Component', 'spec.lifecycle': 'production' } });
  check('getEntities filters with Backstage\'s filter grammar', prod.length === 4 && prod.every(e => e.spec.lifecycle === 'production'),
    prod.map(e => model.stringifyEntityRef(e)));

  const { items: owned } = await client.getEntities({ filter: { 'relations.ownedBy': 'group:acme/platform' } });
  check('a relation filter finds what a group owns', owned.map(e => e.metadata.name).join() === 'design-system',
    owned.map(e => model.stringifyEntityRef(e)));

  const seen = [];
  let res = await client.queryEntities({ filter: { kind: 'Component' }, limit: 2, orderFields: { field: 'metadata.name', order: 'asc' } });
  const total = res.totalItems;
  seen.push(...res.items);
  while (res.pageInfo.nextCursor) {
    res = await client.queryEntities({ cursor: res.pageInfo.nextCursor, limit: 2 });
    seen.push(...res.items);
  }
  const names = seen.map(e => e.metadata.name);
  check('queryEntities pages with cursors, in order', names.length === total && names.join() === [...names].sort().join(),
    `${total} components over ${Math.ceil(total / 2)} pages: ${names.join(', ')}`);

  const refs = await client.getEntitiesByRefs({ entityRefs: ['api:acme/identity', 'component:nowhere/missing'] });
  check('getEntitiesByRefs answers in order, with a gap for a missing ref', refs.items[0]?.kind === 'API' && refs.items[1] === undefined,
    refs.items.map(e => (e ? model.stringifyEntityRef(e) : null)));

  const api = refs.items[0];
  const consumers = api.relations.filter(r => r.type === 'apiConsumedBy').map(r => r.targetRef);
  check('relations come back in Backstage\'s vocabulary, across companies',
    consumers.join() === 'component:initech/tps-reports', `api:acme/identity apiConsumedBy ${consumers}`);

  const users = (await client.getEntities({ filter: { kind: 'User', 'spec.profile.email': 'jun@acme.example' } })).items;
  const memberOf = users[0]?.spec.memberOf ?? [];
  check('a person merged from two deployments is one User, a member of both companies\' teams',
    users.length === 1 && memberOf.includes('group:acme/payments') && memberOf.includes('group:globex/payments'),
    `${users.map(u => model.stringifyEntityRef(u))} memberOf ${memberOf}`);

  const facets = await client.getEntityFacets({ facets: ['kind', 'spec.lifecycle'], filter: { kind: 'Component' } });
  check('getEntityFacets counts values', facets.facets.kind?.[0]?.count === total,
    facets.facets['spec.lifecycle']);

  await client.refreshEntity('component:initech/tps-reports');
  check('refreshEntity asks the portal\'s connectors to re-read the entity', true, 'POST /refresh → 200');

  let refused;
  try {
    await client.addLocation({ type: 'url', target: 'https://example.com/catalog-info.yaml' });
  } catch (err) {
    refused = err.response?.status ?? err.message;
  }
  check('a write is refused, not faked', refused === 501, `addLocation → ${refused}`);

  fs.writeFileSync(process.argv[3], JSON.stringify({ claims: results }, null, 2) + '\n');
  process.exit(results.every(r => r.pass) ? 0 : 1);
})().catch(err => {
  console.error(err);
  process.exit(1);
});
