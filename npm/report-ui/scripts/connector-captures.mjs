// Capture the reader's result in the real offline report, with only repository fixtures.
import { execFileSync } from 'node:child_process';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const captures = [
  // Slug, fixture portal, entity, and the region a reader needs to inspect.
  ['github', 'examples/reference-portal', 'repository:checkout-web', '.sc-block', 'Branch protected'],
  ['git-files', 'examples/reference-portal', 'repository:payments-api', '.seikika-entity', 'Payments API'],
  ['gitlab', 'examples/nested-monorepo/.seikika', 'project:71', '.report-entity-details', 'Related entities'],
  ['scim', 'examples/reference-portal', 'group:checkout', '.seikika-entity', 'Checkout'],
  ['runner', 'packages/sarif/tests', 'py-lint:app/messy.py', '.sc-block', 'No findings'],
  ['workspace', 'examples/repo-portal-starter', 'doc:README.md', '.sc-block', 'Links resolve'],
  ['cloudflare', 'examples/service-catalog', 'service:seikika-demo', 'section', 'Recent deployments'],
  ['grafana', 'examples/service-catalog', 'service:seikika-demo', 'section', 'Grafana metrics'],
];
const work = await mkdtemp(join(tmpdir(), 'connector-captures-'));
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
    const title = page.getByRole('heading', { name: heading, exact: true }).last();
    await title.waitFor();
    await page.evaluate(() => document.fonts.ready);
    const element = await title.evaluateHandle((node, selector) => node.closest(selector), region);
    const target = element.asElement();
    if (!target) throw new Error(`Missing report region for ${slug}`);
    const path = join(root, 'npm/site/public/connectors/screens', slug + '.png');
    if (slug === 'git-files') {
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
