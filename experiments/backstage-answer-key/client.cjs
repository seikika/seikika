#!/usr/bin/env node
// Reads a portal with Backstage's own client (@backstage/catalog-client) and holds every entity to
// Backstage's own validators (@backstage/catalog-model), beside the Backstage it was imported from.
// Exits 1 when a check fails that the real Backstage passes, or an answer differs.
//
// Usage: NODE_PATH=<backstage install>/node_modules SEIKIKA_CATALOG_TOKEN=… node client.cjs BACKSTAGE PORTAL
const { CatalogClient } = require('@backstage/catalog-client');
const model = require('@backstage/catalog-model');

const [backstage, portal] = process.argv.slice(2);
const at = (url, headers) =>
  new CatalogClient({
    discoveryApi: { getBaseUrl: async () => url },
    fetchApi: { fetch: (u, init = {}) => fetch(u, { ...init, headers: { ...init.headers, ...headers } }) },
  });
const real = at(`${backstage}/api/catalog`, { authorization: `Bearer ${process.env.SEIKIKA_CATALOG_TOKEN}` });
const ours = at(`${portal}/x/backstage/api/catalog`, { 'x-seikika-user': 'operator' });
const kinds = ['API', 'Component', 'Domain', 'Group', 'Resource', 'System', 'User'];
const policy = model.EntityPolicies.allOf([
  new model.DefaultNamespaceEntityPolicy(), new model.NoForeignRootFieldsEntityPolicy(),
  new model.FieldFormatEntityPolicy(), new model.SchemaValidEntityPolicy(),
]);
const ref = model.stringifyEntityRef;

async function invalid(entities) {
  const bad = new Map();
  for (const e of entities) {
    try {
      const { relations, ...authored } = e;
      await policy.enforce(authored);
      const valid = model[`${e.kind === 'API' ? 'api' : e.kind.toLowerCase()}EntityV1alpha1Validator`];
      if (!(await valid.check(e))) bad.set(ref(e), `not a ${e.kind}`);
    } catch (error) {
      bad.set(ref(e), error.message.split('\n')[0]);
    }
  }
  return bad;
}

(async () => {
  const filter = { kind: kinds };
  const [a, b] = await Promise.all([real, ours].map(c => c.getEntities({ filter }).then(r => r.items)));
  const [badReal, badOurs] = [await invalid(a), await invalid(b)];
  const newlyInvalid = [...badOurs].filter(([r]) => !badReal.has(r));
  const found = await ours.getEntitiesByRefs({ entityRefs: a.map(ref) });
  const missing = a.map(ref).filter((_, i) => !found.items[i]);
  const definitions = { same: 0, different: [] };
  for (const api of a.filter(e => e.kind === 'API')) {
    const copy = await ours.getEntityByRef(ref(api));
    if (copy?.spec.definition === api.spec.definition) definitions.same++;
    else definitions.different.push(ref(api));
  }
  let paged = 0;
  let cursor;
  do {
    const page = await ours.queryEntities(cursor ? { cursor, limit: 25 } : { filter, limit: 25 });
    paged += page.items.length;
    cursor = page.pageInfo.nextCursor;
  } while (cursor);
  const pass = !newlyInvalid.length && !missing.length && !definitions.different.length && paged === b.length;
  console.log(JSON.stringify({ pass, entities: a.length, portal: b.length, paged, newlyInvalid: newlyInvalid.slice(0, 5), missing, definitions }));
  process.exit(pass ? 0 : 1);
})();
