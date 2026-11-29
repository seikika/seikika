import assert from 'node:assert/strict';
import { globSync } from 'node:fs';
import { basename, dirname } from 'node:path';

// Enter through the directory, so an orphan guide cannot pass by having a working URL.
export async function checkConnectorGuides(page, docsOrigin, root) {
  const expected = globSync('crates/seikika-connector-*/Cargo.toml', { cwd: root })
    .map(file => '/connectors/' + basename(dirname(file)).slice('seikika-connector-'.length) + '/').sort();
  const links = 'a[href^="/connectors/"]';
  const routes = (locator) => locator.locator(links).evaluateAll(items => items
    .map(a => a.pathname).filter(path => /^\/connectors\/[^/]+\/$/.test(path)).sort());
  await page.goto(docsOrigin + 'connectors/');
  assert(expected.length);
  assert.deepEqual(await routes(page.locator('.sl-markdown-content')), expected);
  assert.deepEqual(await routes(page.locator('#starlight__sidebar')), expected);
  for (const route of expected) {
    await page.locator(`.sl-markdown-content a[href="${route}"]`).press('Enter');
    const content = page.locator('.sl-markdown-content');
    const figure = content.locator('figure img');
    await figure.scrollIntoViewIfNeeded();
    await figure.evaluate(img => img.decode());
    assert(await figure.getAttribute('alt'));
    assert(await content.locator('ol[aria-label="Data flow"] li').count() === 3);
    assert(await content.locator('#record-kinds + ul li').count() > 0);
    await content.getByRole('heading', { name: 'Compatibility' }).waitFor();
    assert(await content.locator('a[href^="https://"]').count() > 0);
    await content.locator(`a[href="${route}reference/"]`).first().press('Enter');
    assert.equal(new URL(page.url()).pathname, route + 'reference/');
    assert(await content.locator('table tbody tr').count() > 0);
    await content.locator(`a[href="${route}example/"]`).first().press('Enter');
    assert.equal(new URL(page.url()).pathname, route + 'example/');
    assert.match(await content.innerText(), /seikika report .* --fixtures/);
    await content.locator(`a[href="${route}"]`).last().press('Enter');
    assert.equal(new URL(page.url()).pathname, route);
    await page.goto(docsOrigin + 'connectors/');
  }
}
