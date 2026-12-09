// Exercise the published pages against the packages an operator can actually include.
import assert from 'node:assert/strict';
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'yaml';

export async function checkPackageGuides(page, docsOrigin, root) {
  const prefix = new URL(docsOrigin).pathname.replace(/\/$/, '');
  const manifests = globSync('packages/*/seikika-package.yaml', { cwd: root })
    .map(path => parse(readFileSync(join(root, path), 'utf8')));
  const routes = manifests.map(manifest => `${prefix}/packages/` + manifest.name + '/').sort();
  assert(routes.length > 0);
  const content = page.locator('.sl-markdown-content');
  const cards = content.locator('a.package-card');
  assert.deepEqual(await cards.evaluateAll(items => items.map(a => a.pathname).sort()), routes);
  for (const manifest of manifests) {
    await checkPackageGuide(page, manifest, prefix);
    await page.goto(new URL('packages/', docsOrigin).href);
  }
}

export function packageManifest(root, name) {
  const manifest = parse(readFileSync(join(root, 'packages', name, 'seikika-package.yaml'), 'utf8'));
  assert.equal(manifest.name, name, 'package directory must match its published name');
  return manifest;
}

export async function checkPackageGuide(page, manifest, prefix = '') {
  const content = page.locator('.sl-markdown-content');
  const cards = content.locator('a.package-card');
  const sidebar = page.locator(`#starlight__sidebar a[href^="${prefix}/packages/"]`);
  const sidebarRoutes = await sidebar.evaluateAll(links => links.map(a => a.pathname));
  const path = `${prefix}/packages/` + manifest.name + '/';
  for (const suffix of ['', 'reference/', 'example/']) assert(sidebarRoutes.includes(path + suffix));
  const card = cards.and(content.locator(`a[href="${path}"]`));
  const tasks = await card.getByRole('listitem').allTextContents();
  assert(new Set(tasks).size >= 2, path + ' needs at least two distinct uses');
  assert((await card.innerText()).includes('v' + manifest.version));
  await card.press('Enter');
  const useCases = content.getByRole('list', { name: 'Use cases' });
  await useCases.waitFor();
  const uses = useCases.getByRole('listitem');
  assert.equal(await uses.count(), tasks.length);
  for (const [index, task] of tasks.entries()) assert((await uses.nth(index).innerText()).startsWith(task));
  const guides = content.getByRole('navigation', { name: 'Package guides' });
  await guides.getByRole('link', { name: 'Parameter reference' }).press('Enter');
  assert.equal(new URL(page.url()).pathname, path + 'reference/');
  // The URL changes on commit; wait for the new page before reading its table.
  await page.getByRole('heading', { level: 1, name: /parameter reference$/ }).waitFor();
  const parameters = manifest.parameters ?? {};
  const rows = content.locator('tbody tr');
  assert.deepEqual(await rows.getByRole('rowheader').allTextContents(), Object.keys(parameters));
  for (const [i, param] of Object.values(parameters).entries()) {
    const cells = await rows.nth(i).getByRole('cell').allTextContents();
    assert(cells[2].startsWith(param.description), 'Missing parameter description in ' + path);
    if (param.tighten) assert(cells[2].includes(param.tighten === 'lower' ? 'lower' : 'raise'));
    assert.equal(cells[0], param.type);
    assert.equal(cells[1], Object.hasOwn(param, 'default') ? JSON.stringify(param.default) : 'Required');
  }
  await content.getByRole('link', { name: 'Worked example', exact: true }).press('Enter');
  assert.equal(new URL(page.url()).pathname, path + 'example/');
  await page.getByRole('heading', { level: 1, name: /^Worked example/ }).waitFor();
  assert((await content.innerText()).includes(`seikika report packages/${manifest.name}/tests --fixtures`));
  const image = content.locator(`img[src="/packages/screens/${manifest.name}.png"]`);
  await image.scrollIntoViewIfNeeded();
  await image.evaluate(async img => {
    try {
      await img.decode();
    } catch {
      throw Error('Could not decode package screenshot ' + img.getAttribute('src'));
    }
  });
  assert(await image.getAttribute('alt'));
  await content.getByRole('link', { name: 'Package overview', exact: true }).press('Enter');
  assert.equal(new URL(page.url()).pathname, path);
}
