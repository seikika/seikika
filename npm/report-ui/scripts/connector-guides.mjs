import assert from 'node:assert/strict';
import { globSync } from 'node:fs';
import { basename, dirname } from 'node:path';

// Enter through the directory, so an orphan guide cannot pass by having a working URL.
export async function checkConnectorGuides(page, docsOrigin, root) {
  const prefix = new URL(docsOrigin).pathname.replace(/\/$/, '');
  const expected = globSync('crates/seikika-connector-*/Cargo.toml', { cwd: root })
    .map(file => `${prefix}/connectors/` + basename(dirname(file)).slice('seikika-connector-'.length) + '/').sort();
  const links = `a[href^="${prefix}/connectors/"]`;
  const routes = (locator) => locator.locator(links).evaluateAll((items, base) => items
    .map(a => a.pathname).filter(path => /^\/connectors\/[^/]+\/$/.test(path.slice(base.length))).sort(), prefix);
  await page.goto(docsOrigin + 'connectors/');
  assert(expected.length);
  assert.deepEqual(await routes(page.locator('.sl-markdown-content')), expected);
  assert.deepEqual(await routes(page.locator('#starlight__sidebar')), expected);
  const directory = page.locator('.sl-markdown-content');
  const exampleHeading = directory.getByRole('heading', { name: 'Worked example', exact: true });
  const afterCards = await exampleHeading.evaluate(heading =>
    [...heading.closest('.sl-markdown-content').querySelectorAll('a .uses')].every(list =>
      Boolean(list.compareDocumentPosition(heading) & Node.DOCUMENT_POSITION_FOLLOWING)));
  assert(afterCards, 'Show the connector cards before the worked example');
  for (const route of expected) {
    const card = directory.locator(`a[href="${route}"]`);
    const cardUses = await card.getByRole('list', { name: 'Use cases' }).getByRole('listitem').allTextContents();
    const normalized = cardUses.map(use => use.trim().replace(/\s+/g, ' ').toLowerCase());
    assert(new Set(normalized.filter(Boolean)).size >= 2, `${route} must list distinct uses in the directory`);
    await card.press('Enter');
    // The directory's cards also list use cases, so wait for the guide itself to load.
    await page.waitForURL(url => url.pathname === route);
    const content = page.locator('.sl-markdown-content');
    const uses = content.getByRole('list', { name: 'Use cases' }).getByRole('listitem');
    assert.deepEqual(await uses.getByRole('heading').allTextContents(), cardUses);
    for (const use of await uses.all()) {
      const source = use.getByRole('link', { name: /supporting source/i });
      assert((await source.getAttribute('href'))?.trim(), `${route} needs evidence for each use`);
    }
    const headings = await content.getByRole('heading', { level: 2 }).allTextContents();
    assert(headings.includes('Use cases') && headings.indexOf('Worked example') > headings.indexOf('Use cases'));
    const workedExample = content.getByRole('region', { name: 'Worked example' });
    await workedExample.getByRole('link', { name: 'Follow the worked example' }).waitFor();
    const figure = workedExample.locator('figure img');
    await figure.scrollIntoViewIfNeeded();
    await figure.evaluate(img => img.decode());
    assert(await figure.getAttribute('alt'));
    assert(await content.locator('ol[aria-label="Data flow"] li').count() === 3);
    assert(await content.locator('#record-kinds + ul li').count() > 0);
    await content.getByRole('heading', { name: 'Compatibility' }).waitFor();
    assert(await content.locator('a[href^="https://"]').count() > 0);
    await content.locator(`a[href="${route}reference/"]`).first().press('Enter');
    await page.waitForURL(url => url.pathname === route + 'reference/');
    assert(await content.locator('table tbody tr').count() > 0);
    await content.locator(`a[href="${route}example/"]`).first().press('Enter');
    assert.equal(new URL(page.url()).pathname, route + 'example/');
    await page.getByRole('heading', { level: 1, name: /^Worked example/ }).waitFor();
    assert.match(await content.innerText(), /seikika report .* --fixtures/);
    await content.locator(`a[href="${route}"]`).last().press('Enter');
    assert.equal(new URL(page.url()).pathname, route);
    await page.goto(docsOrigin + 'connectors/');
  }
  await page.goto(docsOrigin + 'connectors/port/');
  await page.getByRole('link', { name: 'See how catalog, actions, and assessments flow' }).press('Enter');
  await page.waitForURL(url => url.pathname === `${prefix}/connectors/port/capabilities/`);
  const diagramPage = page.locator('.sl-markdown-content');
  for (const name of [
    'Keep multiple Port catalogs in view',
    'Delegate a self-service action',
    'Serve Seikika as a Port catalog',
    'Show independent assessments inside Port',
    'Compare a live account with the fixtures',
  ]) {
    const diagram = diagramPage.getByRole('figure', { name });
    await diagram.waitFor();
    assert.equal(await diagram.getByRole('listitem').count(), 3, name);
  }

}
