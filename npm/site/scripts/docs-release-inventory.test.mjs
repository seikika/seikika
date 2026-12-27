import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from 'node:test';
import { introducedIn, inventoryFile, miseConfig, platforms, readInventory, releaseProvides, requirements, stableRelease, starterTools } from '../src/lib/doc-availability.mjs';
import { checkStableEdition, releasedBinaries, withinRateLimit } from './docs-release-inventory.mjs';
import { prepareNextOutput } from "./prepare-next-output.mjs";

const port = ['seikika-connector-port', 'seikika-surface-port'];
const legacy = [...starterTools, 'seikika-connector-workspace'];
const released = { version: '0.9.0', binaries: [...legacy], packages: [] };
const incomplete = { version: '0.10.0', binaries: [...legacy, port[0]], packages: ['port'] };
const complete = { version: '0.10.1', binaries: [...legacy, ...port], packages: ['port'] };
const all = { releases: [incomplete, released, complete] };

test('promo eligibility requires both Port executables and the package in the same release', () => {
  for (const page of ['connectors/port', 'connectors/port/reference', 'packages/port/example']) {
    const keys = requirements(page);
    assert.equal(releaseProvides(incomplete, keys), false);
    assert.equal(releaseProvides(complete, keys), true);
    assert.equal(introducedIn(all, keys), '0.10.1');
  }
  assert.deepEqual(requirements('compare/port', ['port-federation']), ['port-federation']);
  assert.throws(() => requirements('new-guide', ['porrt-federation']), /Unknown documentation capability/);
});

test('builds read a refreshed inventory first and fall back to a newer tracked one', async t => {
  const directory = await mkdtemp(join(tmpdir(), 'seikika-inventory-'));
  t.after(() => rm(directory, { recursive: true }));
  const refreshed = join(directory, 'published-releases.json');
  const tracked = inventoryFile(refreshed);
  assert.match(tracked, /src[\\/]data[\\/]published-releases\.json$/);
  const inventory = readInventory(tracked);
  await writeFile(refreshed, JSON.stringify(inventory));
  assert.equal(inventoryFile(refreshed), refreshed);
  const { version } = stableRelease(inventory);
  const older = inventory.releases.filter(release => release.version !== version);
  await writeFile(refreshed, JSON.stringify({ ...inventory, releases: older }));
  assert.equal(inventoryFile(refreshed), tracked);
});

test('Stable selects a complete starter release in numeric version order', () => {
  const partialStarter = { version: '0.11.0', binaries: ['seikika-cli'], packages: [] };
  assert.equal(stableRelease({ releases: [released, incomplete, partialStarter] }).version, '0.10.0');
  assert.throws(() => stableRelease({ releases: [partialStarter] }), /No complete published release/);
  assert.match(miseConfig(released), /seikika = \{ version = "0.9.0", matching = "seikika-cli-" \}/);
  assert.throws(() => miseConfig(incomplete, port), /does not contain/);
});

test('a linked Pages dispatch builds the requested Stable revision', () => {
  const revision = 'a'.repeat(40);
  const inventory = { releases: [...all.releases.slice(0, 2), { ...complete, revision }] };
  assert.doesNotThrow(() => checkStableEdition(inventory));
  assert.doesNotThrow(() => checkStableEdition(inventory, '123', revision));
  assert.throws(() => checkStableEdition(inventory, '123', 'b'.repeat(40)), /released revision/);
  assert.throws(() => checkStableEdition(inventory, '123', ''), /run ID and revision/);
  assert.throws(() => checkStableEdition(inventory, '', revision), /run ID and revision/);
});

test('a binary is published only when archives and checksums exist for the supported platforms', () => {
  const archives = platforms.flatMap(platform => {
    const file = `seikika-connector-port-${platform}.${platform.endsWith('windows-msvc') ? 'zip' : 'tar.xz'}`;
    return [file, `${file}.sha256`];
  });
  assert.deepEqual(releasedBinaries(archives), ['seikika-connector-port']);
  assert.deepEqual(releasedBinaries(archives.slice(1)), []);
  assert.deepEqual(releasedBinaries(archives.slice(0, -1)), []);
});

test('Next processes HTML files and keeps links to Stable-only content', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'seikika-docs-test-'));
  try {
    const guide = join(dir, 'guide.html');
    await mkdir(guide);
    const content = '<html><head></head><body><a href="/guide.html/#details">Guide</a><a href="/report/">Report</a><a href="/guide.html/" data-docs-channel-switch>Stable</a></body></html>';
    await writeFile(join(dir, 'index.html'), content);
    await writeFile(join(guide, 'index.html'), '<html><head></head></html>');
    const sitemap = join(dir, 'sitemap-0.xml');
    await writeFile(sitemap, '<urlset/>');
    await prepareNextOutput(dir);
    const html = await readFile(join(dir, 'index.html'), 'utf8');
    assert(html.includes('href="/next/guide.html/#details"'));
    assert(html.includes('href="/report/"'));
    assert(html.includes('href="/guide.html/" data-docs-channel-switch'));
    assert(html.includes('<meta name="robots" content="noindex">'));
    await assert.rejects(readFile(sitemap), { code: 'ENOENT' });
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test('portable reports need the supporting CLI and Runner in the same published release', () => {
  const keys = requirements('operators/observations', ['portable-observations']);
  const first = { ...released, version: '0.13.0' };
  const previous = { ...released, version: '0.12.9' };
  const later = { ...released, version: '0.14.0' };
  assert.equal(releaseProvides(previous, keys), false);
  assert.equal(releaseProvides(first, keys), true);
  for (const binary of ['seikika-cli', 'seikika-connector-runner']) {
    assert.equal(releaseProvides({ ...first, binaries: first.binaries.filter(item => item !== binary) }, keys), false);
  }
  assert.equal(introducedIn({ releases: [later, previous, first] }, keys), '0.13.0');
});

test('the starter needs the checkout tool beginning with 0.17', () => {
  const current = { version: '0.17.0', binaries: [...starterTools, 'seikika-facts'], packages: [] };
  assert.equal(stableRelease({ releases: [released, current] }), current);
  assert.match(miseConfig({ ...released, version: '0.16.0' }), /seikika-connector-workspace/);
  assert.match(miseConfig(current), /seikika-facts/);
  assert.doesNotMatch(miseConfig(current), /seikika-connector-workspace/);
  assert.equal(releaseProvides(current, requirements('connectors/workspace')), true);
  assert.throws(() => stableRelease({ releases: [{ ...released, binaries: starterTools }] }));
});

test('a rate limit gets one retry after a bounded wait', () => {
  const limited = Object.assign(new Error('Command failed'), { stderr: 'gh: API rate limit exceeded for installation' });
  const secondary = Object.assign(new Error('Command failed'), { stderr: 'gh: You have exceeded a secondary rate limit' });
  const missing = Object.assign(new Error('Command failed'), { stderr: 'gh: Not Found (HTTP 404)' });
  // limit answer, what the reads do, reads made, seconds paused, error
  for (const [answer, results, count, paused, error] of [
    ['0\n1120', [limited, 'ok'], 2, [125], null],
    ['0\n900', [limited, 'ok'], 2, [5], null],
    ['40\n4000', [secondary, 'ok'], 2, [60], null],
    ['0\n1475', [limited, 'ok'], 2, [480], null],
    ['0\n1476', [limited], 1, [], /resets in 481 seconds/],
    ['', [limited], 1, [], /Command failed/],
    ['0\n1120', [limited, limited], 2, [125], /Command failed/],
    [null, [limited], 1, [], /Command failed/],
    ['0\n1120', [missing], 1, [], /Command failed/],
  ]) {
    let reads = 0;
    const pauses = [];
    const read = () => {
      const result = results[reads++];
      if (result instanceof Error) throw result;
      return result;
    };
    const attempt = () => withinRateLimit(read, {
      limit: () => { if (answer === null) throw new Error('no answer'); return answer; },
      now: () => 1000,
      pause: seconds => pauses.push(seconds),
    });
    if (error) assert.throws(attempt, error);
    else assert.equal(attempt(), 'ok');
    assert.equal(reads, count);
    assert.deepEqual(pauses, paused);
  }
});
