// Check the destinations readers can follow from published general documentation.
// The two marketplace inventories and the report's hash router have dedicated UI tests.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, globSync } from 'node:fs';
import { dirname, join } from 'node:path';

// A newcomer can reach a particular finding from inventory alone, without
// knowing the scorecard name or the syntax of a report link.
export async function checkReadingJourney(page, origin) {
  await page.goto(new URL("reports/openfga.html", origin).href);
  await page.getByRole("link", { name: "Software guide", exact: true }).first().click();
  const tour = page.getByRole("region", { name: /Can Sam read this document/ });
  await tour.waitFor();
  assert.equal(await tour.getByRole("link", { name: /Read source/ }).count(), 4);
  const search = page.getByRole("search", { name: "Find a topic, name or path" }).locator("input");
  await search.fill("release.yaml");
  await search.press("Enter");
  const workflow = page.locator(".guide li").filter({ hasText: ".github/workflows/release.yaml" });
  await workflow.getByRole("link", { name: "Connections", exact: true }).click();
  // Search results also have a checks disclosure. Wait for the destination
  // before pressing Enter so we cannot activate a control about to unmount.
  const checks = page.locator(".connections .item-checks");
  await checks.locator("summary").press("Enter");
  await checks.getByRole("link", { name: /Failed · Pinned to SHA/i }).click();
  const item = page.locator(".tree li").filter({ hasText: "release.yaml" });
  await item.getByRole("button", { name: "Share finding" }).click();
  const url = new URL(await page.getByLabel("View link").inputValue());
  assert.match(url.hash, /&edition=[a-f0-9]{64}$/);
  assert.equal(url.origin, new URL(origin).origin);
  await page.goto(url.href);
  await page.getByText("Matching report data.", { exact: true }).waitFor();
  await item.waitFor();
  url.hash = url.hash.replace(/edition=.+/, "edition=other");
  await page.goto(url.href);
  await page.getByText("Different report data", { exact: true }).waitFor();
  assert.equal(await item.count(), 0);
}

export async function checkPublicGuides(page, origin, root) {
  const source = join(root, 'npm/site/src/content/docs');
  const dist = join(root, 'npm/site/dist');
  const tracked = new Set();
  const files = execFileSync('git', ['ls-files', '-z'], { cwd: root, encoding: 'utf8' });
  for (const file of files.split('\0').filter(Boolean)) {
    for (let path = file; path !== '.' && !tracked.has(path); path = dirname(path)) {
      tracked.add(path);
    }
  }
  const routes = globSync('**/*.{md,mdx}', { cwd: source })
    .filter(path => !/^(connectors|packages)\//.test(path))
    .map(path => ('/' + path.replace(/\.mdx?$/, '') + '/').replace(/\/index\/$/, '/'))
    .filter(path => existsSync(join(dist, path, 'index.html')));

  assert(routes.includes('/'), 'The published inventory must include the project home.');
  assert(routes.includes('/start/'), 'The published inventory must include the documentation home.');
  const previousViewport = page.viewportSize();
  await page.setViewportSize({ width: 320, height: 844 });
  const destinations = new Map();
  for (const path of routes) {
    const url = new URL(path, origin);
    const response = await page.goto(url.href);
    assert.equal(response.status(), 200, path);
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), path + ' overflows at 320px');
    const article = page.locator(path === '/' ? 'main' : 'main .sl-markdown-content').first();
    assert.equal(await article.count(), 1, path + ' needs a rendered article');
    const links = await article.locator('a[href]').evaluateAll(items => items
      .map(link => link.getAttribute('href')));
    for (const href of links) {
      const target = new URL(href, url);
      if (target.origin === 'https://github.com') {
        const match = /^\/seikika\/seikika\/(?:tree|blob)\/main\/(.+)/.exec(target.pathname);
        if (match) assert(tracked.has(decodeURIComponent(match[1]).replace(/\/$/, '')), path + ' links to missing source ' + href);
      }
      if (target.origin !== url.origin && target.origin !== 'https://seikika.com') continue;
      if (!destinations.has(target.pathname)) destinations.set(target.pathname, new Map());
      destinations.get(target.pathname).set(target.hash, path);
    }
  }
  for (const [path, fragments] of destinations) {
    const response = await page.request.get(new URL(path, origin).href);
    assert.equal(response.status(), 200, 'Missing local destination ' + path);
    if (path === '/report/' || path === '/organization-report/') continue;
    const anchors = [...fragments.keys()].filter(Boolean);
    if (!anchors.length) continue;
    if (path === '/reports/openfga.html') {
      for (const hash of anchors) {
        assert.equal(hash, '#overview?view=guide');
        await page.goto(new URL(path + hash, origin).href);
        await page.getByRole('region', { name: /Can Sam read this document/ }).waitFor();
      }
      continue;
    }
    if (path === '/standards/verification.html') {
      for (const hash of anchors) {
        assert.equal(hash, '#catalog/Verification?view=cards');
        await page.goto(new URL(path + hash, origin).href);
        await page.locator('.kind-card').filter({ hasText: 'itoa' }).waitFor();
        assert.equal(await page.locator('.kind-card').count(), 4);
      }
      continue;
    }
    const ids = await page.evaluate(html => Array.from(new DOMParser().parseFromString(html, 'text/html')
      .querySelectorAll('[id]'), element => element.id), await response.text());
    for (const hash of anchors) assert(ids.includes(decodeURIComponent(hash.slice(1))),
      fragments.get(hash) + ' links to missing heading ' + path + hash);
  }
  await page.setViewportSize(previousViewport);
  console.log('Verified links and narrow layout on ' + routes.length + ' general docs pages.');
}
