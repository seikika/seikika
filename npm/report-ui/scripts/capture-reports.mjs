// Capture the reader's result in the real offline report, with only repository fixtures.
import { execFileSync } from 'node:child_process';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const root = fileURLToPath(new URL('../../../', import.meta.url));
// The region around a heading, such as the section a block draws. A rule's heading sits in a
// report card row, which may start folded.
async function regionOf(page, heading, region) {
  if (region === '.rule') await openRows(page);
  const title = page.getByRole('heading', { name: heading, exact: true }).last();
  await title.waitFor();
  return (await title.evaluateHandle((node, selector) => node.closest(selector), region)).asElement();
}

async function openRows(page) {
  await page.locator('.report-card').waitFor();
  await page.evaluate(() => document.querySelectorAll('details.rc-row').forEach(row => { row.open = true; }));
}

// A report card row, opened, named by its scorecard or by one of its rules.
async function scorecardRow(page, heading) {
  await openRows(page);
  const byRule = page.locator('details.rc-row').filter({ has: page.getByRole('heading', { name: heading, exact: true }) });
  const byName = page.locator('details.rc-row').filter({ has: page.locator('.rc-name b').getByText(heading, { exact: true }) });
  const row = byName.or(byRule).first();
  await row.waitFor();
  return row.elementHandle();
}

export async function captureReports(section, captures) {
  const work = await mkdtemp(join(tmpdir(), 'report-captures-'));
  const server = createServer(async (_request, response) => {
    response.writeHead(200, { 'Content-Type': 'text/html', 'Cache-Control': 'no-store' });
    response.end(await readFile(join(work, 'report.html')));
  });
  let browser;
  try {
    await new Promise((resolve, reject) => server.once('error', reject).listen(0, '127.0.0.1', resolve));
    browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
    const page = await browser.newPage({ viewport: { width: 850, height: 900 }, deviceScaleFactor: 1.5, reducedMotion: 'reduce' });
    // Inspect the service observations at their fixture time so the metric values are visible.
    await page.clock.setFixedTime(new Date('2026-09-10T12:02:00Z'));
    for (const [slug, portal, id, region, heading] of captures) {
      execFileSync(process.env.SEIKIKA_BIN || join(root, 'target/debug/seikika'),
        ['report', portal, '--fixtures', '-o', 'html', '--out', join(work, 'report.html')], { cwd: root });
      await page.goto(`http://127.0.0.1:${server.address().port}/${slug}#entity/${encodeURIComponent(id)}`);
      await page.evaluate(() => document.fonts.ready);
      const target = region === '.rc-row' ? await scorecardRow(page, heading) : await regionOf(page, heading, region);
      if (!target) throw new Error(`Missing report region for ${slug}`);
      const path = join(root, 'npm/site/public', section, 'screens', slug + '.png');
      if (section === 'connectors' && slug === 'git-files') {
        const bounds = await target.boundingBox();
        if (!bounds) throw new Error(`Missing visible bounds for ${id}`);
        await page.screenshot({ path, clip: { ...bounds, height: 270 } });
      } else {
        await target.screenshot({ path });
      }
    }
  } finally {
    await browser?.close();
    server.close();
    await rm(work, { recursive: true, force: true });
  }
}
