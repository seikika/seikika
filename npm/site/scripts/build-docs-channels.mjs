import { execFileSync } from 'node:child_process';
import { mkdtemp, rename, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { miseConfig, portInstallTools, readInventory, stableRelease } from '../src/lib/doc-availability.mjs';
import { prepareNextOutput } from './prepare-next-output.mjs';

const cwd = fileURLToPath(new URL('../', import.meta.url));
const repo = fileURLToPath(new URL('../../../', import.meta.url));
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
  const tools = [...portInstallTools, 'seikika-connector-backstage'].filter(binary => stable.binaries.includes(binary));
  await writeFile(join(temp, 'mise.toml'), miseConfig(stable, tools));
  mise(['install']);
  for (const binary of tools.slice(1)) mise(['which', binary]);
  if (portInstallTools.every(binary => stable.binaries.includes(binary))) {
    const archive = join(temp, 'port-example.tar');
    execFileSync('git', ['archive', '--output', archive, stable.revision, 'examples/port-federation', 'packages/port'], { cwd: repo });
    execFileSync('tar', ['-xf', archive, '-C', temp]);
    mise(['exec', '--', 'seikika', 'test', 'examples/port-federation']);
  }
  return mise(['which', 'seikika'], 'pipe').trim();
}

function build(channel, binary) {
  execFileSync('pnpm', ['exec', 'astro', 'build'], { cwd, stdio: 'inherit', env: {
    ...process.env, SEIKIKA_DOCS_CHANNEL: channel, SEIKIKA_STABLE_BIN: binary,
  } });
}

try {
  const binary = process.env.SEIKIKA_STABLE_BIN ? resolve(process.env.SEIKIKA_STABLE_BIN) : await installStable();
  const observed = execFileSync(binary, ['--version'], { encoding: 'utf8' }).trim();
  if (observed !== `seikika ${stable.version}`) throw new Error(`Expected the released Seikika ${stable.version} CLI. Received ${observed}`);
  build('stable', binary);
  build('next', binary);
  await prepareNextOutput(next);
  await rename(next, join(cwd, 'dist/next'));
  await writeFile(join(cwd, 'dist/docs-release.json'), `${JSON.stringify(stable)}\n`);
} finally {
  await rm(temp, { recursive: true, force: true });
}
