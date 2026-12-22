import assert from 'node:assert/strict';
import { releaseProvides } from '../../site/src/lib/doc-availability.mjs';

async function search(page, prefix, term) {
  return page.evaluate(async ({ prefix, term }) => {
    const index = await import(`${prefix}pagefind/pagefind.js`);
    await index.options({ baseUrl: prefix });
    const hits = await index.search(term);
    return Promise.all(hits.results.map(async (hit) => (await hit.data()).url));
  }, { prefix, term });
}

export async function checkDocsChannels(page, origin) {
  const url = (path) => new URL(path, origin).href;
  const release = await (await page.request.get(url('docs-release.json'))).json();
  const port = releaseProvides(release, ['port-federation']);
  const backstage = releaseProvides(release, ['backstage-federation']);
  await page.goto(url('start/install/'));
  const article = page.locator('.sl-markdown-content');
  assert.match(await article.innerText(), new RegExp(`Stable · Seikika ${release.version.replaceAll('.', '\\.')}`));
  assert((await article.innerText()).includes(`version = "${release.version}", matching = "seikika-cli-"`));
  const response = await page.request.get(url('sitemap-0.xml'));
  assert(response.ok());
  const sitemap = await response.text();
  assert(!sitemap.includes('/next/'));
  for (const path of ['connectors/port/', 'connectors/port/reference/', 'packages/port/', 'packages/port/reference/']) {
    assert.equal((await page.request.get(url(path))).status(), port ? 200 : 404, path);
    assert.equal(sitemap.includes(`https://seikika.com/${path}`), port, path);
  }
  await page.goto(url('connectors/'));
  assert.equal(await page.locator('.sl-markdown-content a[href="/connectors/backstage/"]').count(), Number(backstage));
  assert.equal(await page.locator('.sl-markdown-content a[href="/connectors/port/"]').count(), Number(port));
  const workspace = release.binaries.includes('seikika-connector-workspace');
  for (const section of ['.sl-markdown-content', '#starlight__sidebar']) {
    assert.equal(await page.locator(`${section} a[href="/connectors/workspace/"]`).count(), Number(workspace));
  }
  for (const path of ['connectors/workspace/', 'connectors/workspace/reference/', 'connectors/workspace/example/']) {
    assert.equal((await page.request.get(url(path))).status(), 200, path);
    assert.equal((await page.request.get(url('next/' + path))).status(), 200, 'next/' + path);
  }
  assert.equal((await search(page, '/', 'Port catalog standards')).some(path => path === '/packages/port/'), port);
  await page.goto(url('compare/port/'));
  assert.equal(await page.locator('main a[href="/packages/port/"]').count(), Number(port));
  await page.getByRole('link', { name: 'Browse Next docs' }).click();
  await page.waitForURL(url('next/start/'));
  assert((await article.innerText()).includes('Next · Unreleased documentation'));
  assert.equal(await page.locator('meta[name="robots"]').getAttribute('content'), 'noindex');
  assert.equal((await page.request.get(url('next/report/'))).status(), 404);
  assert.equal((await page.request.get(url('report/'))).status(), 200);
  assert((await search(page, '/next/', 'Port catalog standards')).some(path => path === '/next/packages/port/'));
  await page.goto(url('next/connectors/port/reference/'));
  assert.equal(await page.locator('main a[href="/next/packages/port/"]').count(), 1);
  await page.getByRole('link', { name: 'Browse Stable docs' }).click();
  await page.waitForURL(url('start/'));
  console.log(`Stable ${release.version} and Next have independent availability, navigation, and search.`);
}
