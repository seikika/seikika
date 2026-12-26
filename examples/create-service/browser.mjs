// The walk in the guide, in Chromium: ann requests a service in the portal, bob approves it, and
// ann opens it in the catalog.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { launchChromium } from '../../npm/report-ui/scripts/chromium.mjs';

/** Create `name` through the portal at `origin`. `shots` is a directory for screenshots. */
export async function createInBrowser(origin, name, shots) {
  const browser = await launchChromium();
  const shot = (page, file) => shots && page.screenshot({ path: join(shots, `${file}.png`), fullPage: true });
  const open = async (who, hash) => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 2 });
    page.setDefaultTimeout(20_000);
    await page.goto(`${origin}/report/?as=${who}${hash}`);
    return page;
  };
  try {
    const ann = await open('ann', '#actions');
    await ann.getByLabel('Service name (required)').fill(name);
    await ann.getByLabel('Description (required)').fill('Prices a basket.');
    await ann.getByLabel('Owning team (required)').selectOption('platform');
    await ann.getByRole('button', { name: 'Preview action' }).click();
    await ann.getByText(`Create the private repository acme/${name}`).first().waitFor();
    await shot(ann, 'preview');
    await ann.getByRole('button', { name: 'Submit for approval' }).click();
    await ann.getByRole('link', { name: 'Open run details' }).click();
    await ann.getByRole('heading', { name: 'Run timeline' }).waitFor();
    assert.equal(await ann.getByRole('button', { name: 'Approve', exact: true }).count(), 0);

    const bob = await open('bob', new URL(ann.url()).hash);
    await bob.getByRole('button', { name: 'Approve', exact: true }).click();
    await shot(bob, 'approve');
    await bob.getByRole('button', { name: 'Confirm approval' }).click();

    await ann.locator('.action-state').filter({ hasText: /^Succeeded$/ }).waitFor();
    const source = ann.getByRole('link', { name: 'Open result in source system' });
    assert.match(await source.getAttribute('href'), new RegExp(`/acme/${name}$`));
    await shot(ann, 'succeeded');
    await ann.getByRole('link', { name: 'template:create-service' }).click();
    // An open page keeps the snapshot it loaded, which is older than the new service.
    await ann.reload();
    await ann.getByRole('link', { name: new RegExp(name) }).first().click();
    await ann.getByText('v1.0.0').first().waitFor();
    await shot(ann, 'service');
    assert.ok(decodeURIComponent(ann.url()).includes(`service:${name}`), ann.url());
  } finally {
    await browser.close();
  }
}
