#!/usr/bin/env node
// Run a sandbox card as a connector process over stdio, so the native kit can check it:
//   seikika connector test status-api --portal extensions/connectors/sandbox/portal -- node stdio.mjs cards/steady.js
// SEIKIKA_SANDBOX_SESSION sets SESSION (default 0) and SEIKIKA_SANDBOX_SEED the seed;
// SEIKIKA_SANDBOX_OFFLINE=1 makes the card's fetch reject, so CI never depends on outside hosts;
// SEIKIKA_SANDBOX_TIME_SCALE (default 1) multiplies the card's waits over 100 ms, down to 100 ms,
// so checks need not sit through a card's real stalls.
import { readFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { start } from './runtime.mjs';

// `-` reads the card from SEIKIKA_SANDBOX_CODE, for tools that patch a card before running it.
const card = process.argv[2];
if (!card) {
  console.error('usage: node stdio.mjs <card.js | ->');
  process.exit(2);
}
const timeScale = Number(process.env.SEIKIKA_SANDBOX_TIME_SCALE || 1);
if (!(timeScale > 0 && Number.isFinite(timeScale))) {
  console.error(`SEIKIKA_SANDBOX_TIME_SCALE must be a positive number, not ${process.env.SEIKIKA_SANDBOX_TIME_SCALE}`);
  process.exit(2);
}
const proc = start({
  code: card === '-' ? process.env.SEIKIKA_SANDBOX_CODE ?? '' : readFileSync(card, 'utf8'),
  session: Number(process.env.SEIKIKA_SANDBOX_SESSION || 0),
  seed: Number(process.env.SEIKIKA_SANDBOX_SEED || 1),
  offline: process.env.SEIKIKA_SANDBOX_OFFLINE === '1',
  timeScale,
  send: (line) => process.stdout.write(`${line}\n`),
  exit: (reason) => {
    console.error(`connector crashed: ${reason}`);
    process.stdout.end(() => process.exit(70));
  },
});
const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on('line', (line) => proc.deliver(line));
rl.on('close', () => setTimeout(() => process.exit(0), 50));
