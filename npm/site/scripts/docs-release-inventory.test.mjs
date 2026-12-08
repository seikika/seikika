import assert from 'node:assert/strict';
import test from 'node:test';
import { introducedIn, miseConfig, platforms, releaseProvides, requirements, stableRelease, starterTools } from '../src/lib/doc-availability.mjs';
import { releasedBinaries } from './docs-release-inventory.mjs';

const port = ['seikika-connector-port', 'seikika-surface-port'];
const released = { version: '0.9.0', binaries: [...starterTools], packages: [] };
const incomplete = { version: '0.10.0', binaries: [...starterTools, port[0]], packages: ['port'] };
const complete = { version: '0.10.1', binaries: [...starterTools, ...port], packages: ['port'] };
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

test('Stable selects a complete starter release in numeric version order', () => {
  const partialStarter = { version: '0.11.0', binaries: ['seikika-cli'], packages: [] };
  assert.equal(stableRelease({ releases: [released, incomplete, partialStarter] }).version, '0.10.0');
  assert.throws(() => stableRelease({ releases: [partialStarter] }), /No complete published release/);
  assert.match(miseConfig(released), /seikika = \{ version = "0.9.0", matching = "seikika-cli-" \}/);
  assert.throws(() => miseConfig(incomplete, port), /does not contain/);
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
