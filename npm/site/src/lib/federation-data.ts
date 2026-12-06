// Build-time access to the scenarios scripts/federation-data.mjs evaluated with the wasm engine.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Scenario } from './federation';

let cache: Scenario[] | undefined;

export function scenarios(): Scenario[] {
  if (cache) return cache;
  const path = process.env.SEIKIKA_FEDERATION_DATA ?? join(process.cwd(), '.generated/federation.json');
  let text: string;
  try {
    text = readFileSync(path, 'utf8');
  } catch {
    throw new Error(`${path} is missing: run \`node npm/site/scripts/federation-data.mjs\` (the site's build script does)`);
  }
  cache = (JSON.parse(text) as { scenarios: Scenario[] }).scenarios;
  return cache;
}

/** The flagship first, then by pattern. */
export function ordered(): Scenario[] {
  const rank = (s: Scenario) => (s.name === 'acquisition' ? '' : s.result.pattern + s.result.title);
  return [...scenarios()].sort((a, b) => rank(a).localeCompare(rank(b)));
}
