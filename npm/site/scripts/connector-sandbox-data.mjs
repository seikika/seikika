// Build the connector sandbox's engine and check what its pages claim.
//
// 1. Build crates/seikika-connect-wasm for wasm32 (skip with SEIKIKA_CONNECT_WASM=<path to a built
//    .wasm>) and copy it to public/connectors/seikika-connect.wasm, which the pages fetch.
// 2. Run every card in extensions/connectors/sandbox/cards through that engine's conformance
//    kit, as the Workbench does, and require exactly the failures cards.json lists. CI runs the
//    same cards through `seikika connector test` (check-native.mjs), so native and browser agree.
// 3. Play every guided-tour chapter (src/data/connector-tour.json) and check its `expect`.
// 4. Run the fault lab's profiles with seed 1 and check the replay hashes pinned in
//    crates/seikika-connect-core/src/sim.rs.
// 5. Write .generated/connector-sandbox.json: the runtime, the cards, tour verdicts and runs.
//
// Steps 2 to 5 are skipped when their inputs have not changed since the last run (data-cache.mjs;
// SEIKIKA_SITE_CACHE=off, --no-cache or --print runs them anyway).
//
// Run from anywhere: `node npm/site/scripts/connector-sandbox-data.mjs`. Cards run as
// `node stdio.mjs` child processes here, and as Web Workers in the browser.
import { execFileSync, spawn as spawnChild } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { instantiate } from '../src/lib/connectors/engine.mjs';
import { Live, conformance, scaledDelay } from '../src/lib/connectors/driver.mjs';
import { cacheEnabled, dataCache, inputsKey } from './data-cache.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '../..');
const sandbox = join(repo, 'extensions/connectors/sandbox');
const print = process.argv.includes('--print');

// The build checks verdicts, not how a stall feels: the cards' waits and the driver's timers over
// 100 ms run at this scale (scaledDelay; SEIKIKA_SANDBOX_TIME_SCALE overrides it, 1 is real time).
// The browser keeps real time.
const DEFAULT_TIME_SCALE = 0.05;
const timeScale = Number(process.env.SEIKIKA_SANDBOX_TIME_SCALE || DEFAULT_TIME_SCALE);
if (!(timeScale > 0 && Number.isFinite(timeScale))) {
  console.error(`SEIKIKA_SANDBOX_TIME_SCALE must be a positive number, not ${process.env.SEIKIKA_SANDBOX_TIME_SCALE}`);
  process.exit(2);
}
// Tour chapters that stay real time. `deadline`: the card's runtime checks a command's deadline
// against the wall clock and the hub against its scaled clock, so scaled, the hub times the command
// out before the card replies and the chapter loses its `completed` event.
const REAL_TIME = new Set(['deadline']);

let wasm = process.env.SEIKIKA_CONNECT_WASM;
if (!wasm) {
  execFileSync('cargo', ['build', '--locked', '-p', 'seikika-connect-wasm', '--target', 'wasm32-unknown-unknown', '--profile', 'wasm'],
    { cwd: repo, stdio: 'inherit' });
  wasm = join(repo, 'target/wasm32-unknown-unknown/wasm/seikika_connect_wasm.wasm');
}
mkdirSync(join(site, 'public/connectors'), { recursive: true });
copyFileSync(wasm, join(site, 'public/connectors/seikika-connect.wasm'));

const output = join(site, '.generated/connector-sandbox.json');
const cache = dataCache('connector-sandbox');
const key = inputsKey([
  wasm, fileURLToPath(import.meta.url), join(site, 'scripts/data-cache.mjs'),
  join(site, 'src/lib/connectors/engine.mjs'), join(site, 'src/lib/connectors/driver.mjs'),
  join(site, 'src/data/connector-tour.json'), join(repo, 'crates/seikika-connect-core/src/sim.rs'),
  ...['cards.json', 'runtime.mjs', 'stdio.mjs'].map((f) => join(sandbox, f)),
  ...readdirSync(join(sandbox, 'cards')).filter((f) => f.endsWith('.js')).map((f) => join(sandbox, 'cards', f)),
], { timeScale });
if (cacheEnabled() && !print && cache.restore(key, [output])) {
  console.log(`connector sandbox: inputs unchanged (sha256 ${key.slice(0, 12)}), reused the last check's output`);
  process.exit(0);
}
const engine = await instantiate(readFileSync(wasm));

const { cards } = JSON.parse(readFileSync(join(sandbox, 'cards.json'), 'utf8'));
for (const c of cards) c.code = readFileSync(join(sandbox, 'cards', `${c.key}.js`), 'utf8');
const byKey = Object.fromEntries(cards.map((c) => [c.key, c]));

/** A transport that runs a card as `node stdio.mjs`, as `seikika connector test` would. */
function nodeSpawn(code, base = 0, scale = timeScale) {
  return ({ session, onLine, onExit }) => {
    const child = spawnChild(process.execPath, [join(sandbox, 'stdio.mjs'), '-'], {
      env: { ...process.env, SEIKIKA_SANDBOX_SESSION: String(base + session), SEIKIKA_SANDBOX_SEED: '1', SEIKIKA_SANDBOX_OFFLINE: '1', SEIKIKA_SANDBOX_TIME_SCALE: String(scale), SEIKIKA_SANDBOX_CODE: code },
      stdio: ['pipe', 'pipe', 'ignore'],
    });
    createInterface({ input: child.stdout, crlfDelay: Infinity }).on('line', onLine);
    child.on('close', (status) => onExit(`exited with status ${status}`));
    child.stdin.on('error', () => {});
    return { write: (line) => child.stdin.writable && child.stdin.write(`${line}\n`), kill: () => child.kill('SIGKILL') };
  };
}

const wrong = [];

// 2. Every card through the browser engine's kit.
const kit = await Promise.all(cards.map(async (c) => {
  const began = performance.now();
  const results = await conformance(engine, { spawn: nodeSpawn(c.code), records: c.records });
  if (print) console.log('kit', c.key, `${Math.round(performance.now() - began)} ms`);
  const failed = results.filter((r) => !r.passed).map((r) => r.name);
  if (JSON.stringify(failed) !== JSON.stringify(c.kit)) wrong.push(`card ${c.key}: the kit fails ${JSON.stringify(failed)}, cards.json says ${JSON.stringify(c.kit)}`);
  return [c.key, results];
}));

// 3. The tour.
const tour = JSON.parse(readFileSync(join(site, 'src/data/connector-tour.json'), 'utf8'));
async function play(ch) {
  if (ch.sim) {
    const profile = engine.call('profiles').find((p) => p.key === ch.sim.profile).profile;
    const r = engine.call('sim.run', { profile, seed: ch.sim.seed });
    return { invariants_held: r.invariants.filter((i) => i.seikika_holds).length, hash: r.seikika.hash };
  }
  const card = byKey[ch.card];
  const code = ch.append ? `${card.code}\n${ch.append}\n` : card.code;
  const scale = REAL_TIME.has(ch.key) ? 1 : timeScale;
  if (ch.kit) {
    const results = await conformance(engine, { spawn: nodeSpawn(code, ch.session ?? 0, scale), records: card.records });
    return { failed: results.filter((r) => !r.passed).length };
  }
  const events = [];
  const live = new Live(engine, { spawn: nodeSpawn(code, ch.session ?? 0, scale), connector: card.connector, records: card.records, onEvent: (e) => events.push(e), timeScale: scale });
  live.start();
  const ids = [];
  for (const step of ch.steps) {
    ids.push(live.enqueue(step));
    await live.settle(60_000);
  }
  if (ch.settle_ms) await new Promise((r) => setTimeout(r, scaledDelay(ch.settle_ms, scale)));
  const state = await live.settle(1000);
  live.stop();
  const counts = {};
  for (const e of events) counts[e.kind] = (counts[e.kind] ?? 0) + 1;
  return {
    statuses: ids.map((id) => state.commands.find((c) => c.id === id)?.status),
    records: state.records.length,
    events: counts,
  };
}
const verdicts = {};
for (const ch of tour.chapters) {
  const began = performance.now();
  const v = await play(ch);
  verdicts[ch.key] = v;
  for (const [k, want] of Object.entries(ch.expect)) {
    const got = k === 'events' ? Object.fromEntries(Object.keys(want).map((e) => [e, v.events[e] ?? 0])) : v[k];
    if (JSON.stringify(got) !== JSON.stringify(want)) wrong.push(`tour ${ch.key}: ${k} is ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`);
  }
  if (print) console.log(ch.key, JSON.stringify(v), `${Math.round(performance.now() - began)} ms`);
}

// 4. The fault lab's replay hashes.
const pinned = Object.fromEntries([...readFileSync(join(repo, 'crates/seikika-connect-core/src/sim.rs'), 'utf8')
  .matchAll(/\("(\w+)", "([0-9a-f]{16})"\)/g)].map((m) => [m[1], m[2]]));
const profiles = engine.call('profiles');
const runs = profiles.map((p) => {
  const r = engine.call('sim.run', { profile: p.profile, seed: 1 });
  if (pinned[p.key] !== r.seikika.hash) wrong.push(`sim ${p.key}: hash ${r.seikika.hash}, sim.rs pins ${pinned[p.key]}`);
  return { key: p.key, hash: r.seikika.hash };
});
if (print) console.log('hashes', JSON.stringify(runs));

if (wrong.length) {
  console.error(`the connector sandbox no longer does what its pages say:\n${wrong.join('\n')}`);
  process.exit(1);
}
const runtime = readFileSync(join(sandbox, 'runtime.mjs'), 'utf8').replace(/^export /gm, '');
mkdirSync(join(site, '.generated'), { recursive: true });
writeFileSync(output, JSON.stringify({
  runtime, cards, kit: Object.fromEntries(kit), tour: tour.chapters.map((ch) => ({ ...ch, verdict: verdicts[ch.key] })), profiles,
}));
cache.save(key, [output]);
console.log(`connector sandbox: ${cards.length} cards, ${tour.chapters.length} tour chapters, ${profiles.length} fault profiles, engine ${(readFileSync(wasm).length / 1e6).toFixed(1)} MB`);
process.exit(0);
