import { execFileSync } from 'node:child_process';
import { mkdtemp, readFile, rename, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { compareVersions, miseConfig, portInstallTools, readInventory, releaseProvides, stableRelease } from '../src/lib/doc-availability.mjs';
import { packagesAt, releasedBinaries } from './docs-release-inventory.mjs';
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

// Exercise the future Stable navigation before publication. The preview
// lives outside the upload root and never replaces either real edition.
async function rehearseStable() {
  const release = JSON.parse(await readFile(join(repo, '.changeset/release-plan.json'), 'utf8'));
  const version = release.versions.seikika;
  if (!version) return;
  const binary = resolve(process.env.SEIKIKA_BIN);
  if (execFileSync(binary, ['--version'], { encoding: 'utf8' }).trim() !== `seikika ${version}`) {
    throw new Error('The candidate CLI differs from the reviewed portable version');
  }
  const run = (cmd, args) => execFileSync(cmd, args, { cwd: repo, encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 }).trim();
  const plan = JSON.parse(run('dist', ['plan', '--tag=v' + version, '--output-format=json']));
  const binaries = releasedBinaries(Object.keys(plan.artifacts));
  const revision = run('git', ['rev-parse', 'HEAD']);
  const packages = packagesAt(revision);
  const inventory = readInventory();
  inventory.releases.unshift({ version, revision, binaries, packages });
  if (plan.announcement_tag !== 'v' + version || stableRelease(inventory).revision !== revision)
    throw new Error('The candidate is missing a complete distribution plan');
  const file = join(temp, 'candidate.json');
  await writeFile(file, JSON.stringify(inventory));
  execFileSync('pnpm', ['exec', 'astro', 'build', '--outDir', '.generated/candidate'], {
    cwd, stdio: 'inherit', env: { ...process.env, SEIKIKA_DOCS_CHANNEL: 'stable',
      SEIKIKA_DOCS_RELEASES: file, SEIKIKA_STABLE_BIN: binary },
  });
}

try {
  const binary = process.env.SEIKIKA_STABLE_BIN ? resolve(process.env.SEIKIKA_STABLE_BIN) : await installStable();
  const observed = execFileSync(binary, ['--version'], { encoding: 'utf8' }).trim();
  if (observed !== `seikika ${stable.version}`) throw new Error(`Expected the released Seikika ${stable.version} CLI. Received ${observed}`);
  // Replay the checkout's public fixtures with the actual released reader.
  // A local override may have a versioned filename. Never fall back to Next.
  if (process.platform === 'linux' && process.env.SEIKIKA_BIN) {
    await symlink(binary, join(temp, 'seikika'));
    const replay = (script, ...args) => execFileSync('python3', ['-B', 'examples/' + script, ...args], {
      cwd: repo, stdio: 'inherit', timeout: 90000, env: { PATH: temp + ':' + process.env.PATH },
    });
    if (releaseProvides(stable, ['portable-observations'])) replay('portable-observations/smoke.py');
    if (compareVersions(stable.version, '0.14.0') >= 0) {
      replay('portable-datasets/demo.py');
      replay('portable-observations/federation.py');
    }
    if (releaseProvides(stable, ['distributed-inputs'])) {
      replay('input-workers/lab.py', 'all', '--consumers', '5');
      replay('input-workers/sign.py');
      replay('input-workers/refresh.py');
      // CI pins the first readers. On subsequent release PRs also test
      // the immediately preceding Stable edition installed by this build.
      if (process.env.GITHUB_HEAD_REF === 'changeset-release/version-packages') {
        execFileSync('python3', ['-B', 'scripts/data_release.py', 'adjacent', binary,
          stable.version, resolve(process.env.SEIKIKA_BIN)], { cwd: repo, stdio: 'inherit' });
      }
      if (process.env.RELEASE_RUN) {
        execFileSync('python3', ['-B', 'scripts/data_release.py', 'matrix', '--candidate', binary],
          { cwd: repo, stdio: 'inherit' });
      }
    }
  }
  if (process.env.GITHUB_HEAD_REF === 'changeset-release/version-packages') await rehearseStable();
  build('stable', binary);
  build('next', binary);
  await prepareNextOutput(next);
  await rename(next, join(cwd, 'dist/next'));
  await writeFile(join(cwd, 'dist/docs-release.json'), `${JSON.stringify(stable)}\n`);
} finally {
  await rm(temp, { recursive: true, force: true });
}
