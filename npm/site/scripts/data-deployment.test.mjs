import test from 'node:test';
import assert from 'node:assert/strict';
import { inventory, verifyPage } from './data-deployment.mjs';

const release = { version: '0.15.0', binaries: ['seikika-cli', 'seikika-connector-runner'] };
test('the live check covers both editions only after CLI and Runner are available', () => {
  const paths = inventory(release);
  assert.ok(paths.includes('/next/data/') && paths.includes('/data/'));
  assert.ok(paths.length >= 36);
  for (const old of [{ ...release, version: '0.14.0' }, { ...release, binaries: ['seikika-cli'] }]) {
    assert.deepEqual(inventory(old), paths.filter(path => path.startsWith('/next/')));
  }
});

test('a successful HTTP status cannot substitute for the requested guide', () => {
  const html = '<link rel="canonical" href="https://seikika.com/data/learn/"/><h1>Learn</h1>';
  verifyPage('/data/learn/', html);
  assert.throws(() => verifyPage('/next/data/learn/', html));
  assert.throws(() => verifyPage('/data/learn/', 'not found'));
});

test('a stale body or release revision changes the deployment fingerprint', async () => {
  const { fingerprint } = await import('./data-deployment.mjs');
  const run = (revision, body) => fingerprint(async path => path.endsWith('.json')
    ? JSON.stringify({ ...release, revision })
    : '<link rel="canonical" href="https://seikika.com' + path + '"/><h1>' + body + '</h1>');
  const current = await run('abc', 'current');
  assert.notEqual(current, await run('abc', 'previous'));
  assert.notEqual(current, await run('def', 'current'));
});
