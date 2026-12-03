// Build-time access to the evolution simulator's presets, which scripts/federation-data.mjs ran
// with the wasm engine (examples/enterprise-federation/changes.yaml).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

export interface Evolution {
  changes: { name: string; title: string; scenario: string; story: string; change: object; naive: any; planned: any }[];
  peers: { name: string; title: string; scenario: string; story: string; without?: string[]; events?: object[]; rounds: number; trace: any }[];
}

export function evolution(): Evolution {
  const path = process.env.SEIKIKA_EVOLUTION_DATA ?? join(process.cwd(), '.generated/evolution.json');
  try {
    return JSON.parse(readFileSync(path, 'utf8')) as Evolution;
  } catch {
    throw new Error(`${path} is missing: run \`node npm/site/scripts/federation-data.mjs\` (the site's build script does)`);
  }
}
