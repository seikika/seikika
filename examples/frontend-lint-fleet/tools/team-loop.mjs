#!/usr/bin/env node
// The team's side, replayed: the checkout team adopts the platform team's standard in its own
// repository, raises its level the way the package's skill tells an agent to, and the ratchet
// then stops a regression. Exits non-zero if any step does not behave as the story says.
//
//   node examples/frontend-lint-fleet/tools/team-loop.mjs [--toolchain DIR] [--keep]
//
// Needs `seikika` (target/debug is used when present), git, and the toolchain that
// regen-evidence.mjs installs (network on its first run only).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const EXAMPLE = path.resolve(HERE, '..');
const REPO = path.resolve(EXAMPLE, '../..');
const { values } = parseArgs({
  options: {
    toolchain: { type: 'string', default: path.join(process.env.XDG_CACHE_HOME ?? path.join(os.homedir(), '.cache'), 'seikika-frontend-lint-fleet') },
    keep: { type: 'boolean', default: false },
  },
});
const toolchain = path.resolve(values.toolchain);
const built = path.join(REPO, 'target/debug/seikika');
const SEIKIKA = fs.existsSync(built) ? built : 'seikika';

function run(cmd, args, cwd, { allowFail = false, env = {} } = {}) {
  try {
    return { code: 0, out: execFileSync(cmd, args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, ...env } }) };
  } catch (error) {
    if (!allowFail) throw new Error(`${cmd} ${args.join(' ')}: ${error.stderr || error.message}`);
    return { code: error.status ?? 1, out: `${error.stdout ?? ''}${error.stderr ?? ''}` };
  }
}

const checks = [];
function check(name, ok, detail = '') {
  checks.push({ name, ok });
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? `: ${detail}` : ''}`);
}

// 0. A copy of the team's repository, with dependencies installed and lint-inventory on PATH.
execFileSync(process.execPath, [path.join(HERE, 'regen-evidence.mjs'), '--toolchain', toolchain, '--check'], { stdio: 'inherit' });
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'checkout-'));
const repo = path.join(work, 'checkout');
fs.cpSync(path.join(EXAMPLE, 'fleet/acme/web/checkout'), repo, {
  recursive: true,
  filter: (src) => !src.includes(`${path.sep}.fleet`),
});
fs.symlinkSync(path.join(toolchain, 'node_modules'), path.join(repo, 'node_modules'));
const bin = path.join(work, 'bin');
fs.mkdirSync(bin);
fs.writeFileSync(path.join(bin, 'lint-inventory'), `#!/bin/sh\nexec node ${JSON.stringify(path.join(REPO, 'npm/lint-inventory/bin/lint-inventory.mjs'))} "$@"\n`, { mode: 0o755 });
// Clear the forge's project variables: on GitHub Actions GITHUB_REPOSITORY names this repository,
// and the checkout's id must come from its origin remote, as on a developer's machine.
const env = { PATH: `${bin}${path.delimiter}${process.env.PATH}`, CI_PROJECT_PATH: '', GITHUB_REPOSITORY: '' };
run('git', ['init', '-q', '-b', 'main'], repo);
run('git', ['remote', 'add', 'origin', 'git@gitlab.acme.example:acme/web/checkout.git'], repo);
fs.writeFileSync(path.join(repo, '.gitignore'), 'node_modules\n.eslintcache\n');

// 1. Adopt: the team portal from team-portal/, with the package vendored for offline use.
fs.mkdirSync(path.join(repo, '.seikika'));
const manifest = fs.readFileSync(path.join(EXAMPLE, 'team-portal/seikika.yaml'), 'utf8');
fs.writeFileSync(path.join(repo, '.seikika/seikika.yaml'), manifest);
run(SEIKIKA, ['vendor', path.join(REPO, 'packages/frontend-lint'), '--portal', '.seikika'], repo);
fs.writeFileSync(
  path.join(repo, '.seikika/seikika.yaml'),
  manifest.replace(/package: github:seikika\/seikika\/packages\/frontend-lint@\S+/, 'package: packages/frontend-lint'),
);
run('git', ['add', '-A'], repo);
run('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', 'commit', '-qm', 'Adopt the front-end lint standard'], repo);

// The same id the organization's fleet report uses: lint-inventory reads it from the remote.
const UNIT = 'unit:acme/web/checkout:.';
function score() {
  const out = run(SEIKIKA, ['report', '.seikika', '-o', 'json'], repo, { env }).out;
  return JSON.parse(out).scores['frontend-lint'][UNIT];
}
function failing(s) {
  return Object.entries(s.rules ?? {}).filter(([, o]) => (o.outcome ?? o) === 'fail').map(([r]) => r).sort();
}

const before = score();
check('Adopting the standard reports the same level the organization sees', before.level === 'bronze', before.level);
check(
  'The team sees why: errors, a CI job allowed to fail, no hook, no agent instructions, suppressions',
  JSON.stringify(failing(before)) === JSON.stringify(['agents-know-the-command', 'blocks-ci', 'guarded-before-commit', 'measured-clean', 'suppressions-paid-down']),
  failing(before).join(', '),
);
const baseline = run(SEIKIKA, ['report', '.seikika', '--baseline', '.seikika/results.json', '--update'], repo, { env });
check('The first run records a baseline', baseline.code === 0 && fs.existsSync(path.join(repo, '.seikika/results.json')));

// 2. Raise the level, as the package's raise-lint-level skill tells an agent to.
run(path.join(repo, 'node_modules/.bin/eslint'), ['--fix', '.'], repo, { allowFail: true }); // @acme/no-deep-imports fixes itself
const address = path.join(repo, 'src/address.jsx');
fs.writeFileSync(address, fs.readFileSync(address, 'utf8').replace('  const unused = 1;\n', ''));
const ci = path.join(repo, '.gitlab-ci.yml');
fs.writeFileSync(ci, fs.readFileSync(ci, 'utf8').replace('  allow_failure: true\n', ''));
fs.writeFileSync(path.join(repo, 'AGENTS.md'), '# Checkout\n\nRun `npm run lint` before handing off a change. Fix findings; do not add eslint-disable comments.\n');
fs.mkdirSync(path.join(repo, '.husky'));
fs.writeFileSync(path.join(repo, '.husky/pre-commit'), 'npx lint-staged\n');
const pkgFile = path.join(repo, 'package.json');
const pkg = JSON.parse(fs.readFileSync(pkgFile, 'utf8'));
pkg.devDependencies = { ...pkg.devDependencies, husky: '^9.1.7', 'lint-staged': '^16.2.0' };
pkg['lint-staged'] = { '*.{js,jsx}': 'eslint --fix' };
fs.writeFileSync(pkgFile, `${JSON.stringify(pkg, null, 2)}\n`);

const after = score();
check('After the fixes the package is at silver', after.level === 'silver', after.level);
check('Only the suppressed legacy-http debt stands between it and gold', JSON.stringify(failing(after)) === JSON.stringify(['suppressions-paid-down']), failing(after).join(', '));
const improved = run(SEIKIKA, ['report', '.seikika', '--baseline', '.seikika/results.json', '--update'], repo, { env });
check('The ratchet records the improvement', improved.code === 0, improved.out.split('\n').find((l) => l.trim()) ?? '');
run('git', ['add', '-A'], repo);
run('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', 'commit', '-qm', 'Raise front-end lint to silver'], repo);

// 3. A later change imports a component's internals with a default import, which no fixer can rewrite.
fs.writeFileSync(path.join(repo, 'src/promo.jsx'), "import Banner from '@acme/ui/src/banner/Banner';\n\nexport const Promo = () => <Banner />;\n");
const regressed = run(SEIKIKA, ['report', '.seikika', '--baseline', '.seikika/results.json'], repo, { env, allowFail: true });
check('The ratchet fails the regression', regressed.code === 1, regressed.out.split('\n').filter((l) => /regress|worse|silver|measured/.test(l)).slice(0, 2).join(' | '));

if (values.keep) console.log(`kept ${repo}`);
else fs.rmSync(work, { recursive: true, force: true });
const failed = checks.filter((c) => !c.ok).length;
console.log(`${checks.length - failed} passed, ${failed} failed`);
process.exitCode = failed ? 1 : 0;
