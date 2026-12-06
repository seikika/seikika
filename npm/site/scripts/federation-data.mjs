// Build the federation playground's engine and the catalog's data.
//
// 1. Build crates/seikika-org-wasm for wasm32 (skip with SEIKIKA_ORG_WASM=<path to a built .wasm>).
// 2. Copy it to public/federation/seikika-org.wasm, which the playground fetches.
// 3. Evaluate every examples/enterprise-federation/orgs/*.yaml with that same module, so the
//    static catalog pages show exactly what the playground computes, and write
//    .generated/federation.json.
// 4. Run every change and peer network in examples/enterprise-federation/changes.yaml through
//    the same module (the evolution simulator), check each against its `expect`, and write
//    .generated/evolution.json.
//
// Steps 3 and 4 are skipped when their inputs have not changed since the last run (data-cache.mjs;
// SEIKIKA_SITE_CACHE=off or --no-cache runs them anyway).
//
// Run from anywhere: `node npm/site/scripts/federation-data.mjs`. Fails if a scenario's own
// assertions fail, because the catalog advertises them as passing.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'yaml';
import { cacheEnabled, dataCache, inputsKey } from './data-cache.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '../..');
const orgs = join(repo, 'examples/enterprise-federation/orgs');

let wasm = process.env.SEIKIKA_ORG_WASM;
if (!wasm) {
  execFileSync('cargo', ['build', '--locked', '-p', 'seikika-org-wasm', '--target', 'wasm32-unknown-unknown', '--profile', 'wasm'],
    { cwd: repo, stdio: 'inherit' });
  wasm = join(repo, 'target/wasm32-unknown-unknown/wasm/seikika_org_wasm.wasm');
}
mkdirSync(join(site, 'public/federation'), { recursive: true });
copyFileSync(wasm, join(site, 'public/federation/seikika-org.wasm'));

const outputs = ['federation.json', 'evolution.json'].map((f) => join(site, '.generated', f));
const changesFile = join(repo, 'examples/enterprise-federation/changes.yaml');
const cache = dataCache('federation');
const key = inputsKey([
  wasm, fileURLToPath(import.meta.url), join(site, 'scripts/data-cache.mjs'), changesFile,
  ...readdirSync(orgs).filter((f) => f.endsWith('.yaml')).map((f) => join(orgs, f)),
], { yaml: createRequire(import.meta.url)('yaml/package.json').version });
if (cacheEnabled() && cache.restore(key, outputs)) {
  console.log(`federation: inputs unchanged (sha256 ${key.slice(0, 12)}), reused the last check's output`);
  process.exit(0);
}

const module = await WebAssembly.compile(readFileSync(wasm));

/** Evaluate one scenario in a fresh instance, as the playground does. */
async function evaluate(text) {
  return call('seikika_evaluate', text);
}

/** Run one evolution simulator request (JSON) in a fresh instance, as the simulator does. */
async function simulate(request) {
  const result = await call('seikika_simulate', JSON.stringify(request));
  if (result.error) throw new Error(`simulator: ${result.error}`);
  return result;
}

async function call(name, text) {
  let memory;
  const env = { seikika_random: (ptr, len) => crypto.getRandomValues(new Uint8Array(memory.buffer, ptr, len)) };
  const instance = await WebAssembly.instantiate(module, { env });
  memory = instance.exports.memory;
  const { seikika_alloc, seikika_free } = instance.exports;
  const input = new TextEncoder().encode(text);
  const ptr = seikika_alloc(input.length);
  new Uint8Array(memory.buffer, ptr, input.length).set(input);
  const packed = instance.exports[name](ptr, input.length);
  const out = Number(packed >> 32n);
  const len = Number(packed & 0xffffffffn);
  const result = JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, out, len)));
  seikika_free(out, len);
  return result;
}

const scenarios = [];
const failures = [];
for (const file of readdirSync(orgs).filter((f) => f.endsWith('.yaml')).sort()) {
  const yaml = readFileSync(join(orgs, file), 'utf8');
  const result = await evaluate(yaml);
  if (result.ok !== true) failures.push(`${file}: ${JSON.stringify(result.scenarioErrors ?? result.assertions?.filter((a) => !a.passed))}`);
  scenarios.push({ name: result.name, file: `examples/enterprise-federation/orgs/${file}`, yaml, result });
}
if (failures.length) {
  console.error(`federation scenarios failed:\n${failures.join('\n')}`);
  process.exit(1);
}
mkdirSync(join(site, '.generated'), { recursive: true });
writeFileSync(join(site, '.generated/federation.json'), JSON.stringify({ scenarios }));
console.log(`federation: ${scenarios.length} scenarios, engine ${(readFileSync(wasm).length / 1e6).toFixed(1)} MB`);

// The evolution simulator's presets, run both ways; the outcome each story tells is checked, as
// crates/seikika-org/tests/evolution.rs checks it.
const presets = parse(readFileSync(changesFile, 'utf8'));
const yamlOf = Object.fromEntries(scenarios.map((s) => [s.name, s.yaml]));
const wrong = [];
const changes = [];
for (const c of presets.changes) {
  const run = (planned) => simulate({ kind: 'change', scenario: yamlOf[c.scenario], change: c.change, planned });
  const [naive, planned] = [await run(false), await run(true)];
  const blocked = planned.plan.blocked != null;
  if (naive.trace.ok !== c.expect.naive) wrong.push(`${c.name}: naive ok is ${naive.trace.ok}`);
  if (planned.trace.ok !== true) wrong.push(`${c.name}: a planned state broke an invariant`);
  if (blocked !== (c.expect.planned === 'blocked')) wrong.push(`${c.name}: planned blocked is ${blocked}`);
  changes.push({ ...c, naive, planned });
}
const peers = [];
for (const p of presets.peers) {
  const trace = await simulate({ kind: 'peers', scenario: yamlOf[p.scenario], without: p.without ?? [], events: p.events ?? [], rounds: p.rounds });
  const last = trace.rounds.at(-1).nodes;
  for (const [node, want] of Object.entries(p.expect?.federated ?? {})) {
    if (JSON.stringify(last[node].federated) !== JSON.stringify(want)) wrong.push(`${p.name}: ${node} federates ${last[node].federated}`);
  }
  peers.push({ ...p, trace });
}
if (wrong.length) {
  console.error(`evolution presets no longer do what their stories say:\n${wrong.join('\n')}`);
  process.exit(1);
}
writeFileSync(join(site, '.generated/evolution.json'), JSON.stringify({ changes, peers }));
cache.save(key, outputs);
console.log(`evolution: ${changes.length} changes, ${peers.length} peer networks`);
