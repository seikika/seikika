// Compare the actual Pages responses to the files we approved for upload.
// Use the existing availability rule and derive the routes from their sources.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { readdirSync } from 'node:fs';
import { releaseProvides } from '../src/lib/doc-availability.mjs';

const guides = new URL('../src/content/docs/data/', import.meta.url);
const dist = new URL('../dist/', import.meta.url);
const origin = 'https://seikika.com';

export function inventory(release) {
  const routes = readdirSync(guides).filter(name => /\.mdx?$/.test(name)).sort()
    .map(name => name.startsWith('index.') ? '/data/' : '/data/' + name.split('.')[0] + '/');
  assert.ok(routes.length >= 18 && new Set(routes).size === routes.length, 'incomplete guide collection');
  const next = routes.map(path => '/next' + path);
  return releaseProvides(release, ['distributed-inputs']) ? next.concat(routes) : next;
}

export function verifyPage(path, html) {
  assert.ok(html.includes('rel="canonical" href="' + origin + path + '"') && html.includes('<h1'),
    'missing or misrouted guide ' + path);
}

async function deployed(path) {
  const response = await fetch(origin + path + '?data-check=' + Date.now(), {
    redirect: 'error', signal: AbortSignal.timeout(15000),
  });
  assert.equal(response.status, 200, path + ' returned ' + response.status);
  return response.text();
}

async function built(path) {
  return readFile(new URL(path.slice(1) + (path.endsWith('/') ? 'index.html' : ''), dist), 'utf8');
}

export async function fingerprint(load) {
  const manifest = await load('/docs-release.json');
  const release = JSON.parse(manifest);
  const paths = inventory(release);
  const hash = createHash('sha256').update(manifest);
  for (let i = 0; i < paths.length; i += 4) {
    const batch = paths.slice(i, i + 4);
    const pages = await Promise.all(batch.map(load));
    for (const [index, path] of batch.entries()) {
      verifyPage(path, pages[index]);
      hash.update(path).update('\0').update(pages[index]).update('\0');
    }
  }
  console.error('Verified ' + paths.length + ' routes with Stable ' + release.version);
  return hash.digest('hex');
}

if (import.meta.main) {
  const [, , mode, expected] = process.argv;
  assert.ok(mode === 'built' || mode === 'live', 'choose built or live [expected SHA-256]');
  const digest = await fingerprint(mode === 'live' ? deployed : built);
  if (expected !== undefined) assert.equal(digest, expected, 'deployed guides differ from the build');
  console.log(digest);
}
