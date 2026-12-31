// Follow the worked example pages: run their fixture commands, then check that each **label** a
// page tells the reader to look for is in the report it builds.
//
//   node npm/report-ui/scripts/example-pages.mjs [CONNECTOR_OR_PACKAGE...]
import { execFile } from 'node:child_process';
import { globSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { promisify } from 'node:util';
import { launchChromium } from './chromium.mjs';
import { commands, labels, mentioned, normalize, promisedPasses, unnamedPortal } from './example-pages.lib.mjs';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const docs = 'npm/site/src/content/docs/';
const seikika = process.env.SEIKIKA_BIN || join(root, 'target/debug/seikika');
const run = promisify(execFile);
const PARALLEL = 3;
// Pages of the report where a reader starts.
const STARTS = ['', '#scorecards', '#scorecards?role=meta', '#catalog'];
// Labels that need something the fixture replay does not have.
const LIVE = {
  'connectors/kubernetes': ['Events, CPU and memory, and logs'],
};

async function reportText(browser, file, page) {
  const tab = await browser.newPage({ reducedMotion: 'reduce' });
  try {
    // Replay at the observations' own time, as the screenshots do, so that values are not stale.
    await tab.clock.setFixedTime(new Date('2026-09-10T12:02:00Z'));
    const url = pathToFileURL(file).href;
    await tab.goto(url);
    const data = JSON.parse(await tab.locator('#seikika-report-data').textContent());
    let text = Object.keys(data.catalog).join('\n');
    const routes = [...STARTS, ...mentioned(page, data.entities).map(id => `#entity/${encodeURIComponent(id)}`)];
    for (const route of routes) {
      await tab.goto('about:blank');
      await tab.goto(url + route);
      await tab.locator('main').first().waitFor();
      text += '\n' + await tab.evaluate(() => {
        const named = [...document.querySelectorAll('main [aria-label], main [title]')]
          .flatMap(node => [node.getAttribute('aria-label'), node.getAttribute('title')]);
        document.querySelectorAll('script, style').forEach(node => node.remove());
        return [document.body.textContent, ...named].join('\n');
      });
    }
    return normalize(text);
  } finally {
    await tab.close();
  }
}

async function check(browser, name, work) {
  const page = readFileSync(join(root, docs, name, 'example.md'), 'utf8');
  const problems = [];
  let text = '';
  for (const [index, command] of commands(page).entries()) {
    if (unnamedPortal(command)) problems.push(`"${command.join(' ')}" names no portal, so it uses the checkout's own`);
    const [verb, ...args] = command;
    const out = args.indexOf('--out');
    if (verb === 'test') {
      const { stdout } = await run(seikika, command, { cwd: root });
      const promised = promisedPasses(page);
      if (promised !== undefined && !stdout.includes(`${promised} passed, 0 failed`)) {
        problems.push(`promises ${promised} passed, got: ${stdout.trim().split('\n').at(-1)}`);
      }
    } else if (verb === 'report' && args.includes('--fixtures') && out >= 0) {
      const file = join(work, `${name.replace('/', '-')}-${index}.html`);
      args[out + 1] = file;
      await run(seikika, [verb, ...args], { cwd: root });
      text += await reportText(browser, file, page);
    }
  }
  if (text) {
    const missing = labels(page).filter(label => !text.includes(normalize(label)) && !LIVE[name]?.includes(label));
    problems.push(...missing.map(label => `the report does not show "${label}"`));
  }
  return problems;
}

const chosen = process.argv.slice(2);
const names = globSync('{connectors,packages}/*/example.md', { cwd: join(root, docs) })
  .map(file => file.slice(0, -'/example.md'.length))
  .filter(name => chosen.length === 0 || chosen.includes(name) || chosen.includes(name.split('/')[1]))
  .sort();
if (names.length === 0) throw new Error(`No example page for ${chosen.join(', ')}`);
const work = mkdtempSync(join(tmpdir(), 'example-pages-'));
const browser = await launchChromium();
let failed = 0;
try {
  const queue = [...names];
  await Promise.all(Array.from({ length: PARALLEL }, async () => {
    for (let name = queue.shift(); name; name = queue.shift()) {
      const problems = await check(browser, name, work).catch(error => [error.message]);
      failed += problems.length;
      for (const problem of problems) console.error(`${docs}${name}/example.md: ${problem}`);
    }
  }));
} finally {
  await browser.close();
  rmSync(work, { recursive: true, force: true });
}
if (failed) process.exit(1);
console.log(`${names.length} example pages match their reports`);
