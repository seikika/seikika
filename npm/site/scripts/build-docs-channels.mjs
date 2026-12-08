import { execFileSync } from 'node:child_process';
import { globSync } from 'node:fs';
import { mkdtemp, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { miseConfig, readInventory, stableRelease, starterTools } from '../src/lib/doc-availability.mjs';

const cwd = fileURLToPath(new URL('../', import.meta.url));
const stable = stableRelease(readInventory());
const next = join(cwd, '.generated/next');
const temp = await mkdtemp(join(tmpdir(), 'seikika-docs-install-'));
const installEnv = {
  ...process.env, MISE_DATA_DIR: join(temp, 'data'), MISE_STATE_DIR: join(temp, 'state'),
  MISE_TRUSTED_CONFIG_PATHS: temp, MISE_OFFLINE: '0',
};

function mise(args, stdio = 'inherit') {
  return execFileSync('mise', args, { cwd: temp, env: installEnv, encoding: 'utf8', stdio });
}

async function installStable() {
  const extra = stable.binaries.filter(binary => /^seikika-(connector|surface)-(backstage|port)$/.test(binary));
  await writeFile(join(temp, 'mise.toml'), miseConfig(stable, [...starterTools, ...extra]));
  mise(['install']);
  for (const binary of [...starterTools.slice(1), ...extra]) mise(['which', binary]);
  return mise(['which', 'seikika'], 'pipe').trim();
}

function build(channel, binary) {
  execFileSync('pnpm', ['exec', 'astro', 'build'], { cwd, stdio: 'inherit', env: {
    ...process.env, SEIKIKA_DOCS_CHANNEL: channel, SEIKIKA_STABLE_BIN: binary,
  } });
}

async function normalizeNextLinks(dir) {
  const files = globSync('**/*.html', { cwd: dir });
  const routes = new Set(files.filter(file => file.endsWith('index.html'))
    .map(file => '/' + file.slice(0, -'index.html'.length)));
  for (const file of files) {
    const path = join(dir, file);
    const original = await readFile(path, 'utf8');
    // Author root-relative links once. Rebase only anchors whose destination exists in Next.
    let updated = original.replace(/<a\s[^>]*>/g, anchor => {
      if (anchor.includes('data-docs-channel-switch')) return anchor;
      return anchor.replace(/\shref="(\/(?!\/)[^"]*)"/, (attribute, href) => {
        const route = href.split(/[?#]/, 1)[0];
        return routes.has(route.endsWith('/') ? route : `${route}/`) ? ` href="/next${href}"` : attribute;
      });
    });
    if (!updated.includes('name="robots"')) updated = updated.replace('</head>', '<meta name="robots" content="noindex"></head>');
    if (updated !== original) await writeFile(path, updated);
  }
  for (const file of globSync('sitemap*.xml', { cwd: dir })) await rm(join(dir, file));
}

try {
  const binary = process.env.SEIKIKA_STABLE_BIN ? resolve(process.env.SEIKIKA_STABLE_BIN) : await installStable();
  const observed = execFileSync(binary, ['--version'], { encoding: 'utf8' }).trim();
  if (observed !== `seikika ${stable.version}`) throw new Error(`Expected the released Seikika ${stable.version} CLI. Received ${observed}`);
  build('stable', binary);
  build('next', binary);
  await normalizeNextLinks(next);
  await rename(next, join(cwd, 'dist/next'));
  await writeFile(join(cwd, 'dist/docs-release.json'), `${JSON.stringify(stable)}\n`);
} finally {
  await rm(temp, { recursive: true, force: true });
}
