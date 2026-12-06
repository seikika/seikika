#!/usr/bin/env node
// Run every sandbox card through `seikika connector test` and compare the failing checks with
// cards.json. A card whose kit ran no checks, or whose exit status disagrees with its failures,
// is wrong too. Cards run offline, with their waits at SEIKIKA_SANDBOX_TIME_SCALE (default 0.05, as
// the site's check runs them; 1 is real time). Usage: node check-native.mjs path/to/seikika
import { execFile } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const seikika = process.argv[2];
if (!seikika) {
  console.error('usage: node check-native.mjs <seikika binary>');
  process.exit(2);
}
const DEFAULT_TIME_SCALE = '0.05';
const timeScale = process.env.SEIKIKA_SANDBOX_TIME_SCALE || DEFAULT_TIME_SCALE;
const { cards } = JSON.parse(readFileSync(join(here, 'cards.json'), 'utf8'));
const run = (card) => new Promise((resolve) => {
  execFile(seikika, ['connector', 'test', '--name', card.connector, '--portal', join(here, 'portal'), '--',
    process.execPath, join(here, 'stdio.mjs'), join(here, 'cards', `${card.key}.js`)],
  { env: { ...process.env, SEIKIKA_SANDBOX_SESSION: '0', SEIKIKA_SANDBOX_SEED: '1', SEIKIKA_SANDBOX_OFFLINE: '1', SEIKIKA_SANDBOX_TIME_SCALE: timeScale }, timeout: 600_000 },
  (err, stdout, stderr) => {
    const lines = String(stdout).split('\n');
    const failed = lines.filter((l) => l.startsWith('FAIL  ')).map((l) => l.slice(6).replace(/ {2}\(.*$/, ''));
    resolve({ card, failed, total: lines.filter((l) => /^(PASS|FAIL) {2}/.test(l)).length, err, stderr: String(stderr) });
  });
});
/** Why a card's kit run disagrees with cards.json, or '' when it agrees. */
function diagnose(card, failed, total, err, stderr) {
  if (total === 0) return `the kit ran no checks (${err?.message ?? 'no error'}): ${stderr.trim().split('\n').at(-1) ?? ''}`;
  if (Boolean(err) !== failed.length > 0) return `exit ${err?.code ?? 0} disagrees with ${failed.length} failing checks`;
  if (JSON.stringify(failed) !== JSON.stringify(card.kit)) return `fails ${JSON.stringify(failed)}, cards.json says ${JSON.stringify(card.kit)}`;
  return '';
}
let wrong = 0;
for (const { card, failed, total, err, stderr } of await Promise.all(cards.map(run))) {
  const why = diagnose(card, failed, total, err, stderr);
  if (why) wrong++;
  console.log(`${why ? 'DIFF' : 'ok  '} ${card.key}: ${total - failed.length}/${total} checks pass${why ? `; ${why}` : ''}`);
}
process.exit(wrong ? 1 : 0);
