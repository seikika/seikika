// Fill in an imported Backstage template's form in Chromium, and follow the run to its result.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { launchChromium } from '../../npm/report-ui/scripts/chromium.mjs';

/** Create `name` through the portal at `origin`. `shots` is a directory for screenshots. */
export async function createInBrowser(origin, name, shots) {
  const browser = await launchChromium();
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 2 });
  page.setDefaultTimeout(20_000);
  const shot = (file) => shots && page.screenshot({ path: join(shots, `${file}.png`), fullPage: true });
  try {
    await page.goto(`${origin}/report/?as=ann#actions`);
    await page.getByLabel('Service name (required)').waitFor();
    assert.equal(await page.getByLabel(/^Tables/).count(), 0, 'the tables wait for a database');
    await page.getByLabel('Service name (required)').fill(name);
    await page.getByLabel('Description (required)').fill('Prices a basket.');
    await page.getByLabel('Owner (required)').fill('group:checkout');
    await page.getByLabel('Database').selectOption({ label: 'PostgreSQL' });
    await page.getByLabel(/^Tables/).fill('prices');
    await page.getByLabel('Repository (required)').fill(name);
    await shot('template-form');
    await page.getByRole('button', { name: 'Preview action' }).click();
    await page.getByText(`acme/${name}`).first().waitFor();
    await shot('template-preview');
    await page.getByRole('button', { name: /^(Run|Submit)/ }).click();
    await page.getByRole('link', { name: 'Open run details' }).click();
    await page.locator('.action-state').filter({ hasText: /^Succeeded$/ }).waitFor();
    await shot('template-succeeded');
    const opened = page.getByRole('link', { name: 'Open the repository' });
    assert.match(await opened.getAttribute('href'), new RegExp(`/acme/${name}[.]git$`));
  } finally {
    await browser.close();
  }
}
