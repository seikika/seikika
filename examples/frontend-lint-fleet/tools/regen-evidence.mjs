#!/usr/bin/env node
// Regenerate the fleet mirror's evidence: each project's `.fleet.json`, the CI artifacts its
// default-branch pipeline would publish, and the organization's central scan. Every report is
// produced by running the real linter (pinned below) on the project's own files and config.
//
//   node examples/frontend-lint-fleet/tools/regen-evidence.mjs [--toolchain DIR] [--check]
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
const FLEET = path.join(EXAMPLE, 'fleet');

/** The toolchain the CI jobs and the central scan use, pinned and locked in tools/toolchain/. */
const LOCKED = path.join(HERE, 'toolchain');
export const TOOLCHAIN = JSON.parse(fs.readFileSync(path.join(LOCKED, 'package.json'), 'utf8')).dependencies;

const sha = (s) => crypto.createHash('sha1').update(s).digest('hex');
const GITLAB = 'https://gitlab.acme.example';

/**
 * The group as GitLab lists it. `ci` is what the default-branch pipeline runs and publishes;
 * `central` marks projects the platform team scans with its own toolchain because their CI
 * publishes nothing it can read. `stale` pipelines ran on the previous commit.
 */
export const PROJECTS = [
  { id: 201, path: 'acme/web/storefront', ci: { job: 'eslint', file: 'eslint-report.json', run: ['eslint', '.', '--format', 'json'] } },
  { id: 202, path: 'acme/web/checkout', ci: { job: 'lint', file: 'eslint-report.json', run: ['eslint', '.', '--format', 'json'] } },
  { id: 203, path: 'acme/platform/design-system', ci: { job: 'eslint', file: 'eslint-report.json', run: ['eslint', '.', '--format', 'json'] } },
  { id: 204, path: 'acme/platform/eslint-config' },
  { id: 205, path: 'acme/data/analytics', central: true },
  { id: 206, path: 'acme/marketing/landing' },
  { id: 207, path: 'acme/internal/admin-console', central: true },
  { id: 208, path: 'acme/mobile/companion-web', ci: { job: 'biome', file: 'gl-code-quality.json', run: ['biome', 'ci', '.', '--reporter=gitlab', '--colors=off'] } },
  { id: 209, path: 'acme/labs/edge-widgets', ci: { job: 'oxlint', file: 'oxlint-report.json', run: ['oxlint', '--format=json'] } },
  { id: 210, path: 'acme/web/frontend-monorepo', ci: { job: 'lint-web', file: 'eslint-report.json', cwd: 'apps/web', run: ['eslint', '.', '--format', 'json'], stale: true } },
  { id: 211, path: 'acme/legacy/partner-portal' },
  { id: 212, path: 'acme/tools/release-bot' },
  { id: 213, path: 'acme/web/gift-cards', status: 'empty', error: 'The repository has no commits.' },
  { id: 214, path: 'acme/platform/ci-components' },
  { id: 215, path: 'acme/data/ml-notebooks', status: 'error', error: 'GET /projects/215/repository/branches/main: 403 Forbidden' },
];

function sh(cmd, args, opts = {}) {
  return execFileSync(cmd, args, { encoding: 'utf8', maxBuffer: 64 << 20, stdio: ['ignore', 'pipe', 'pipe'], ...opts });
}

/** Run a linter; linters exit non-zero when they find problems, so keep stdout either way. */
function lint(bin, args, cwd) {
  try {
    return sh(bin, args, { cwd });
  } catch (error) {
    if (typeof error.stdout === 'string' && error.stdout.trim()) return error.stdout;
    throw new Error(`${path.basename(bin)} ${args.join(' ')} in ${cwd}: ${error.stderr || error.message}`);
  }
}

function installToolchain(dir) {
  const stamp = path.join(dir, 'toolchain.sha256');
  const lock = fs.readFileSync(path.join(LOCKED, 'package-lock.json'));
  const want = crypto.createHash('sha256').update(lock).digest('hex');
  if (!fs.existsSync(stamp) || fs.readFileSync(stamp, 'utf8') !== want) {
    fs.mkdirSync(dir, { recursive: true });
    for (const f of ['package.json', 'package-lock.json']) fs.copyFileSync(path.join(LOCKED, f), path.join(dir, f));
    // The lockfile, as written; no install scripts (the linters ship prebuilt binaries).
    sh('npm', ['ci', '--ignore-scripts', '--no-audit', '--no-fund'], { cwd: dir, stdio: 'inherit' });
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

/** Copy a project into the toolchain's build area, so its config resolves the pinned packages. */
function stage(toolchain, project) {
  const dest = path.join(toolchain, 'builds', project.path);
  fs.rmSync(dest, { recursive: true, force: true });
  fs.cpSync(path.join(FLEET, project.path), dest, {
    recursive: true,
    filter: (src) => !src.split(path.sep).includes('.fleet') && !src.endsWith('.fleet.json'),
  });
  return dest;
}

/** Rewrite the build area's absolute paths to GitLab's runner layout (/builds/<project path>/...). */
function asRunner(text, toolchain) {
  return text.split(`${path.join(toolchain, 'builds')}/`).join('/builds/');
}

function pretty(text) {
  try {
    return `${JSON.stringify(JSON.parse(text), stable, 2)}\n`;
  } catch {
    return text;
  }
}

/** Drop run-dependent fields (timings, thread counts) so the artifact is reproducible. */
function stable(key, value) {
  return ['start_time', 'threads_count', 'elapsed', 'usedDeprecatedRules'].includes(key) ? undefined : value;
}

function bin(toolchain, name) {
  return path.join(toolchain, 'node_modules', '.bin', name);
}

function regenerate(fleet, toolchain) {
  for (const p of PROJECTS) {
    const revision = sha(`${p.path}@2`);
    const meta = {
      id: p.id,
      path: p.path,
      defaultBranch: 'main',
      revision: p.status ? null : revision,
      webUrl: `${GITLAB}/${p.path}`,
      status: p.status ?? 'mirrored',
      error: p.error ?? null,
      artifacts: [],
    };
    const dir = path.join(fleet, p.path);
    fs.mkdirSync(dir, { recursive: true });
    const evidence = path.join(dir, '.fleet');
    fs.rmSync(evidence, { recursive: true, force: true });
    if (p.ci) {
      const cwd = path.join(stage(toolchain, p), p.ci.cwd ?? '');
      const out = asRunner(pretty(lint(bin(toolchain, p.ci.run[0]), p.ci.run.slice(1), cwd)), toolchain);
      const file = `.fleet/artifacts/${p.ci.job}/${p.ci.file}`;
      fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
      fs.writeFileSync(path.join(dir, file), out);
      meta.artifacts.push({
        job: p.ci.job,
        file,
        revision: p.ci.stale ? sha(`${p.path}@1`) : revision,
        base: p.ci.cwd ?? '',
      });
    }
    if (p.central) {
      // The central scan runs the pinned ESLint with each project's own config. A config the
      // pinned version cannot load (eslintrc, removed in ESLint 10) yields an error, not a score.
      const cwd = stage(toolchain, p);
      let out;
      try {
        out = asRunner(pretty(sh(bin(toolchain, 'eslint'), ['.', '--format', 'json'], { cwd })), toolchain);
      } catch (error) {
        out = typeof error.stdout === 'string' && error.stdout.trim().startsWith('[') ? asRunner(pretty(error.stdout), toolchain) : null;
        if (out === null) meta.centralError = `eslint ${TOOLCHAIN.eslint}: ${String(error.stderr).split('\n').find((l) => l.trim() && !/^(Oops|ESLint: )/.test(l)) ?? 'failed'}`.trim();
      }
      if (out !== null) {
        const file = '.fleet/central/eslint-report.json';
        fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
        fs.writeFileSync(path.join(dir, file), out);
        meta.central = { file, revision, toolchain: `eslint@${TOOLCHAIN.eslint}` };
      }
    }
    fs.writeFileSync(path.join(dir, '.fleet.json'), `${JSON.stringify(meta, null, 2)}\n`);
  }
}

function main() {
  const { values } = parseArgs({
    options: {
      toolchain: { type: 'string', default: path.join(process.env.XDG_CACHE_HOME ?? path.join(os.homedir(), '.cache'), 'seikika-frontend-lint-fleet') },
      check: { type: 'boolean', default: false },
    },
  });
  const toolchain = path.resolve(values.toolchain);
  installToolchain(toolchain);
  if (!values.check) {
    regenerate(FLEET, toolchain);
    console.log(`regenerated evidence for ${PROJECTS.length} projects under ${path.relative(process.cwd(), FLEET)}`);
    return 0;
  }
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'fleet-check-'));
  fs.cpSync(FLEET, scratch, { recursive: true });
  regenerate(scratch, toolchain);
  const diff = (() => {
    try {
      sh('diff', ['-r', FLEET, scratch]);
      return '';
    } catch (error) {
      return error.stdout;
    }
  })();
  fs.rmSync(scratch, { recursive: true, force: true });
  if (diff) {
    process.stderr.write(`${diff}\nfleet evidence is stale: rerun without --check and review the diff\n`);
    return 1;
  }
  console.log('fleet evidence matches the pinned toolchain');
  return 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) process.exitCode = main();
