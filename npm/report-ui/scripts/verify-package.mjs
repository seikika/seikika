// Run from the repository root after the normal workspace install and CLI build.
import { spawnSync } from 'node:child_process';
import { mkdtemp, rm } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
import { checkPackageGuide, packageManifest } from '../../site/scripts/check-package-guides.mjs';
import { servePackageBuild } from '../../site/scripts/serve-package-build.mjs';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const slug = process.argv[2];
const cli = process.env.SEIKIKA_BIN ?? join(root, 'target/debug/seikika');
const stages = ['manifest', 'validate', 'fixtures', 'site-build', 'browser'].map(name => ({ name, status: 'not-run' }));
const report = { format: 'seikika-package-verification/v1', package: slug, stages, remaining: ['other package guides', 'Storybook', 'federation', 'repository ratchet and CI'] };

function run(command, args, cwd = root) {
  const result = spawnSync(command, args, { cwd, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
  if (result.error) throw result.error;
  if (result.status !== 0) throw Error((result.stderr + result.stdout).trim().slice(-5000) || 'terminated');
  return result.stdout;
}

async function navigate(output, manifest) {
  const server = await servePackageBuild(root, output);
  try {
    const browser = await chromium.launch({ executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE });
    try {
      const page = await browser.newPage();
      page.setDefaultTimeout(5000);
      await page.goto(new URL('/packages/', server.url).href);
      await checkPackageGuide(page, manifest);
    } finally {
      await browser.close();
    }
  } finally {
    await server.stop();
  }
}

let output, manifest;
const fixtures = `packages/${slug}/tests`;
const tasks = [
  () => {
    if (process.argv.length !== 3 || !/^[a-z0-9][a-z0-9-]*$/.test(slug)) throw Error('expected one package slug');
    manifest = packageManifest(root, slug);
  },
  () => run(cli, ['validate', fixtures]),
  () => {
    const summary = JSON.parse(run(cli, ['test', fixtures, '--format', 'json']));
    if (!(summary.results.length || summary.authz_tests.length) || summary.failed !== 0) {
      throw Error('expected at least one passing fixture');
    }
    stages[2].expectations = summary.results.length;
    stages[2].authorizationSuites = summary.authz_tests.length;
  },
  async () => {
    output = await mkdtemp(join(root, 'node_modules/.package-verify-'));
    run('pnpm', ['exec', 'astro', 'build', '--outDir', output], join(root, 'npm/site'));
  },
  () => navigate(output, manifest),
];
try {
  for (const [i, task] of tasks.entries()) {
    try {
      await task();
      stages[i].status = 'passed';
    } catch (error) {
      Object.assign(stages[i], { status: 'failed', detail: error.message });
      process.exitCode = 1;
      break;
    }
  }
} finally {
  if (output) await rm(output, { recursive: true, force: true });
  console.log(JSON.stringify(report, null, 2));
}
