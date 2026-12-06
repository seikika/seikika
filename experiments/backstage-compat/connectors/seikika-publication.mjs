#!/usr/bin/env node
// A Seikika connector that reads a Seikika publication (the report a portal publishes: a repo
// portal's committed report.json, or a served portal's /v1/views/report) and emits one record per
// entity, with its fields and scorecard levels. It is federation's "results up" as a connector:
// a parent portal can map these records like any source, and the Backstage adapter
// (../adapters/backstage-module-seikika) can put them in a Backstage catalog.
//
// SEIKIKA_CONNECTOR_CONFIG: {"path": "…/report.json"} or {"url": "https://portal", "token": "…"}
// Record kind `entity`: externalId seikika:<source path>/<entity id>; data {portal, path, id,
// kind, fields, provenance, scores: {<scorecard>: {level, rules}}}. Children nested in the
// publication are flattened, each under its source path (parent/child), so a parent of parents
// sees every portal it may read, labelled by where it came from.
import { readFile } from 'node:fs/promises';
import { serve, ConnectorError } from '../../../extensions/connectors/node/index.mjs';

const config = JSON.parse(process.env.SEIKIKA_CONNECTOR_CONFIG ?? '{}');

async function publication() {
  if (config.path) return JSON.parse(await readFile(config.path, 'utf8'));
  if (!config.url) throw new ConnectorError('invalid_config', 'config needs path or url');
  const res = await fetch(new URL('/v1/views/report', config.url), {
    headers: config.token ? { Authorization: `Bearer ${config.token}` } : {},
    signal: AbortSignal.timeout(15_000),
  });
  if (!res.ok) throw new ConnectorError('upstream', `publication answered HTTP ${res.status}`);
  return res.json();
}

function* flatten(report, path) {
  const kindOf = new Map(Object.entries(report.catalog ?? {}).flatMap(([k, ids]) => ids.map(id => [id, k])));
  for (const [id, entity] of Object.entries(report.entities ?? {})) {
    const scores = Object.fromEntries(Object.entries(report.scores ?? {})
      .filter(([, byEntity]) => byEntity[id]).map(([card, byEntity]) => [card, byEntity[id]]));
    yield [`seikika:${path}/${id}`, { portal: report.portalName ?? report.portal, path, id,
      kind: kindOf.get(id) ?? null, fields: entity.fields ?? {}, provenance: entity.provenance ?? {},
      scores, asOf: report.publication?.asOf ?? null }];
  }
  for (const child of report.children ?? []) {
    if (child.report) yield* flatten(child.report, `${path}/${child.key}`);
  }
}

async function* scan() {
  const report = await publication();
  yield* flatten(report, report.portalName ?? report.portal ?? 'portal');
}

await serve({
  name: 'seikika-publication',
  version: '0.1.0',
  kinds: { entity: { scan } },
});
