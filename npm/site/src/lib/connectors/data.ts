// Build-time access to what scripts/connector-sandbox-data.mjs checked with the wasm engine.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

export interface Card {
  key: string; title: string; connector: string; records: string[]; ids: string[];
  proves: string; summary: string; kit: string[]; code: string;
}
export interface Check { name: string; passed: boolean; detail: string }
export interface Chapter {
  key: string; title: string; lesson: string; card?: string; session?: number; append?: string;
  steps?: Record<string, unknown>[]; settle_ms?: number; kit?: boolean; sim?: { profile: string; seed: number };
  expect: Record<string, unknown>; verdict: Record<string, unknown>;
}
export interface Profile { key: string; title: string; profile: Record<string, number> }
export interface SandboxData { runtime: string; cards: Card[]; kit: Record<string, Check[]>; tour: Chapter[]; profiles: Profile[] }

let cache: SandboxData | undefined;

export function sandbox(): SandboxData {
  if (cache) return cache;
  const path = process.env.SEIKIKA_CONNECTOR_SANDBOX_DATA ?? join(process.cwd(), '.generated/connector-sandbox.json');
  let text: string;
  try {
    text = readFileSync(path, 'utf8');
  } catch {
    throw new Error(`${path} is missing: run \`node npm/site/scripts/connector-sandbox-data.mjs\` (the site's build script does)`);
  }
  cache = JSON.parse(text) as SandboxData;
  return cache;
}
