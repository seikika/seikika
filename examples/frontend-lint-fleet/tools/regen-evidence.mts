#!/usr/bin/env node
// Regenerate the evidence that every fixture in this example and the frontend-lint package's local
// test portal comes from, by running the real linters (pinned in tools/toolchain/):
//
// - each fleet project's `.fleet.json` (what GitLab would answer: the latest default-branch
//   pipeline, its jobs, their `allow_failure` and status) and the artifacts its lint jobs keep,
//   each produced by the project's own linter command on its own files and config;
// - packages/frontend-lint/tests/local/fixtures/: the workspace and runner connectors' records
//   for a small checkout, from a real ESLint run.
//
// The GitLab fixtures (fixtures/gitlab.ndjson here and in the package's tests) are the gitlab
// connector's own reading of these fleets through a fake GitLab API:
// `SEIKIKA_UPDATE_FIXTURES=1 cargo test -p seikika-connector-gitlab --test fleet_fixtures`.
//
//   node examples/frontend-lint-fleet/tools/regen-evidence.mts [--toolchain DIR] [--check]
//
// Network: the first run installs tools/toolchain's lockfile with npm ci into DIR (default: a cache
// directory). --check regenerates into a scratch copy and fails if any committed file differs.
import { execFileSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const EXAMPLE = path.resolve(HERE, '..');
const REPO = path.resolve(EXAMPLE, '../..');
const FLEET = path.join(EXAMPLE, 'fleet');
const LOCAL = path.join(REPO, 'packages/frontend-lint/tests/local');

/** The toolchain the CI jobs use, pinned and locked in tools/toolchain/. */
const LOCKED = path.join(HERE, 'toolchain');

/** A lint step: the linter's own command, run where the job runs it, and the file it keeps. */
interface Lint {
  bin: 'eslint' | 'oxlint' | 'biome';
  args: string[];
  /** Directory the job runs the linter in, relative to the project. */
  cwd?: string;
  /** The artifact, relative to the project root. */
  file: string;
}

interface Job {
  name: string;
  allowFailure?: boolean;
  lint?: Lint;
  /** Also keep the linter's `--print-config`: per package for ESLint, once for Oxlint. */
  printConfig?: 'eslint' | 'oxlint';
}

/** A project as GitLab lists it. `stale`: the latest pipeline ran on the previous commit. */
interface Project {
  id: number;
  path: string;
  status?: 'empty' | 'forbidden';
  stale?: boolean;
  jobs?: Job[];
}

const eslintJson: Lint = { bin: 'eslint', args: ['.', '--format', 'json'], file: 'eslint-report.json' };

export const PROJECTS: Project[] = [
  { id: 201, path: 'acme/web/storefront', jobs: [{ name: 'eslint', lint: eslintJson, printConfig: 'eslint' }, { name: 'build' }] },
  { id: 202, path: 'acme/web/checkout', jobs: [{ name: 'lint', allowFailure: true, lint: eslintJson }] },
  { id: 203, path: 'acme/platform/design-system', jobs: [{ name: 'eslint', lint: eslintJson, printConfig: 'eslint' }] },
  { id: 204, path: 'acme/platform/eslint-config', jobs: [{ name: 'lint' }] },
  { id: 205, path: 'acme/data/analytics', jobs: [{ name: 'pytest' }] },
  { id: 206, path: 'acme/marketing/landing', jobs: [{ name: 'pages' }] },
  { id: 207, path: 'acme/internal/admin-console' }, // CI on Jenkins: GitLab has no pipeline
  { id: 208, path: 'acme/mobile/companion-web', jobs: [{ name: 'biome', lint: { bin: 'biome', args: ['ci', '.', '--reporter=gitlab', '--colors=off'], file: 'gl-code-quality.json' } }] },
  { id: 209, path: 'acme/labs/edge-widgets', jobs: [{ name: 'oxlint', lint: { bin: 'oxlint', args: ['--format=gitlab'], file: 'gl-code-quality.json' }, printConfig: 'oxlint' }] },
  { id: 210, path: 'acme/web/frontend-monorepo', stale: true, jobs: [{ name: 'lint-web', lint: { ...eslintJson, cwd: 'apps/web' } }] },
  { id: 211, path: 'acme/legacy/partner-portal', jobs: [{ name: 'build' }] },
  { id: 212, path: 'acme/tools/release-bot' },
  { id: 213, path: 'acme/web/gift-cards', status: 'empty' },
  { id: 214, path: 'acme/platform/ci-components' },
  { id: 215, path: 'acme/data/ml-notebooks', status: 'forbidden' },
];

interface Run {
  code: number;
  stdout: string;
  stderr: string;
}

function run(cmd: string, args: string[], cwd: string, env: NodeJS.ProcessEnv = {}): Run {
  try {
    const stdout = execFileSync(cmd, args, { cwd, encoding: 'utf8', maxBuffer: 64 << 20, stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, ...env } });
    return { code: 0, stdout, stderr: '' };
  } catch (error) {
    const e = error as { status?: number; stdout?: string; stderr?: string; message: string };
    return { code: e.status ?? 1, stdout: e.stdout ?? '', stderr: e.stderr ?? e.message };
  }
}

function must(r: Run, what: string): string {
  if (r.code !== 0) throw new Error(`${what}: ${r.stderr}`);
  return r.stdout;
}

function installToolchain(dir: string): void {
  const stamp = path.join(dir, 'toolchain.sha256');
  const want = crypto.createHash('sha256').update(fs.readFileSync(path.join(LOCKED, 'package-lock.json'))).digest('hex');
  if (!fs.existsSync(stamp) || fs.readFileSync(stamp, 'utf8') !== want) {
    fs.mkdirSync(dir, { recursive: true });
    for (const f of ['package.json', 'package-lock.json']) fs.copyFileSync(path.join(LOCKED, f), path.join(dir, f));
    // The lockfile, as written; no install scripts (the linters ship prebuilt binaries).
    execFileSync('npm', ['ci', '--ignore-scripts', '--no-audit', '--no-fund'], { cwd: dir, stdio: 'inherit' });
    fs.writeFileSync(stamp, want);
  }
  // The organization's own packages come from the fleet, as a private registry would serve them.
  const scope = path.join(dir, 'node_modules', '@acme');
  fs.rmSync(scope, { recursive: true, force: true });
  fs.mkdirSync(scope, { recursive: true });
  for (const name of ['eslint-plugin', 'eslint-config']) {
    fs.cpSync(path.join(FLEET, 'acme/platform/eslint-config/packages', name), path.join(scope, name), { recursive: true });
  }
}

const bin = (toolchain: string, name: string): string => path.join(toolchain, 'node_modules', '.bin', name);

/** Copy a project into the toolchain's build area, so its config resolves the pinned packages. */
function stage(toolchain: string, project: Project): string {
  const dest = path.join(toolchain, 'builds', project.path);
  fs.rmSync(dest, { recursive: true, force: true });
  fs.cpSync(path.join(FLEET, project.path), dest, {
    recursive: true,
    filter: (src) => !src.split(path.sep).includes('.fleet') && !src.endsWith('.fleet.json'),
  });
  return dest;
}

/** GitLab's runner layout: the build area's absolute paths become /builds/<project path>/... */
const asRunner = (text: string, toolchain: string): string => text.split(`${path.join(toolchain, 'builds')}/`).join('/builds/');

function pretty(text: string): string {
  try {
    return `${JSON.stringify(JSON.parse(text), null, 2)}\n`;
  } catch {
    return text;
  }
}

/** Package directories (holding a package.json) under `root`, as GitLab's tree would list them. */
function packages(root: string, rel = '.'): string[] {
  const dir = path.join(root, rel);
  const found = fs.existsSync(path.join(dir, 'package.json')) ? [rel] : [];
  for (const e of fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    if (e.isDirectory() && e.name !== 'node_modules' && !e.name.startsWith('.')) {
      found.push(...packages(root, rel === '.' ? e.name : `${rel}/${e.name}`));
    }
  }
  return found;
}

function write(file: string, text: string): void {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
}

function regenerateFleet(fleet: string, toolchain: string): void {
  for (const p of PROJECTS) {
    const dir = path.join(fleet, p.path);
    fs.mkdirSync(dir, { recursive: true });
    fs.rmSync(path.join(dir, '.fleet'), { recursive: true, force: true });
    const meta: Record<string, unknown> = { id: p.id, status: p.status === undefined ? 'read' : p.status };
    if (p.jobs) {
      const staged = stage(toolchain, p);
      const jobs = p.jobs.map((job) => {
        const artifacts: string[] = [];
        let failed = false;
        const keep = (rel: string, text: string): void => {
          write(path.join(dir, '.fleet/artifacts', job.name, rel), asRunner(pretty(text), toolchain));
          artifacts.push(rel);
        };
        if (job.lint) {
          // Linters exit non-zero when they find problems: the job fails, the report is kept.
          const r = run(bin(toolchain, job.lint.bin), job.lint.args, path.join(staged, job.lint.cwd ?? ''));
          if (!r.stdout.trim()) throw new Error(`${p.path} ${job.name}: ${r.stderr}`);
          failed = r.code !== 0;
          keep(job.lint.file, r.stdout);
        }
        if (job.printConfig === 'eslint') {
          for (const unit of packages(staged)) {
            const r = run(bin(toolchain, 'eslint'), ['--print-config', `${unit}/index.js`], staged);
            if (r.code === 0) keep(unit === '.' ? 'eslint-config.json' : `${unit}/eslint-config.json`, r.stdout);
          }
        } else if (job.printConfig === 'oxlint') {
          keep('oxlint-config.json', must(run(bin(toolchain, 'oxlint'), ['--print-config'], staged), `${p.path} oxlint --print-config`));
        }
        return { name: job.name, status: failed ? 'failed' : 'success', allowFailure: job.allowFailure ?? false, artifacts };
      });
      const blocked = jobs.some((j) => j.status === 'failed' && !j.allowFailure);
      meta.pipeline = { current: !p.stale, status: blocked ? 'failed' : 'success', jobs };
    }
    write(path.join(dir, '.fleet.json'), `${JSON.stringify(meta, null, 2)}\n`);
  }
}

/**
 * The package's local test portal: its checkout, staged where the portal's `root` points, in a Git
 * repository whose origin names it, with the toolchain installed; then each connector's records.
 */
function regenerateLocal(out: string, toolchain: string): void {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'frontend-lint-local-'));
  const portal = path.join(work, 'packages/frontend-lint/tests/local');
  fs.cpSync(LOCAL, portal, { recursive: true, filter: (src) => !src.includes(`${path.sep}fixtures`) });
  fs.cpSync(path.join(REPO, 'packages/frontend-lint'), path.join(work, 'packages/frontend-lint'), {
    recursive: true,
    filter: (src) => !src.includes(`${path.sep}tests${path.sep}`),
  });
  const repo = path.join(portal, 'repo');
  must(run('git', ['init', '-q', '-b', 'main'], repo), 'git init');
  must(run('git', ['remote', 'add', 'origin', 'https://gitlab.acme.example/acme/checkout.git'], repo), 'git remote');
  fs.symlinkSync(path.join(toolchain, 'node_modules'), path.join(repo, 'node_modules'));
  const seikika = fs.existsSync(path.join(REPO, 'target/debug/seikika')) ? path.join(REPO, 'target/debug/seikika') : 'seikika';
  const env = { PATH: `${path.join(toolchain, 'node_modules', '.bin')}${path.delimiter}${process.env.PATH}`, GITHUB_REPOSITORY: '', CI_PROJECT_PATH: '' };
  for (const name of ['lint-files', 'lint']) {
    const records = must(run(seikika, ['connector', 'records', '--name', name, '--portal', 'packages/frontend-lint/tests/local'], work, env), `records ${name}`);
    write(path.join(out, `${name}.ndjson`), records);
  }
  fs.rmSync(work, { recursive: true, force: true });
}

function diff(a: string, b: string): string {
  const r = run('diff', ['-r', a, b], process.cwd());
  return r.code === 0 ? '' : r.stdout;
}

function main(): number {
  const { values } = parseArgs({
    options: {
      toolchain: { type: 'string', default: path.join(process.env.XDG_CACHE_HOME ?? path.join(os.homedir(), '.cache'), 'seikika-frontend-lint-fleet') },
      check: { type: 'boolean', default: false },
    },
  });
  const toolchain = path.resolve(values.toolchain ?? '');
  installToolchain(toolchain);
  if (!values.check) {
    regenerateFleet(FLEET, toolchain);
    regenerateLocal(path.join(LOCAL, 'fixtures'), toolchain);
    console.log(`regenerated ${PROJECTS.length} projects' evidence and the package's local fixtures`);
    console.log('now: SEIKIKA_UPDATE_FIXTURES=1 cargo test -p seikika-connector-gitlab --test fleet_fixtures');
    return 0;
  }
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'fleet-check-'));
  fs.cpSync(FLEET, path.join(scratch, 'fleet'), { recursive: true });
  regenerateFleet(path.join(scratch, 'fleet'), toolchain);
  regenerateLocal(path.join(scratch, 'local'), toolchain);
  const stale = diff(FLEET, path.join(scratch, 'fleet')) + diff(path.join(LOCAL, 'fixtures'), path.join(scratch, 'local'));
  fs.rmSync(scratch, { recursive: true, force: true });
  if (stale) {
    process.stderr.write(`${stale}\nevidence is stale: rerun without --check and review the diff\n`);
    return 1;
  }
  console.log('fleet evidence and local fixtures match the pinned toolchain');
  return 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = main();
