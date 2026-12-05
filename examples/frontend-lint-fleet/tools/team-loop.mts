#!/usr/bin/env node
// The team's side, replayed: the checkout team adopts the platform team's standard in its own
// repository, raises its level the way the package's raise-lint-level skill tells an agent to,
// and the ratchet then stops a regression. Exits non-zero if any step does not behave as the
// story says.
//
//   node examples/frontend-lint-fleet/tools/team-loop.mts [--toolchain DIR] [--keep]
//
// The team portal (team-portal/seikika.yaml) declares only Seikika's own workspace and runner
// connectors: the facts come from package.json, the setup files and the team's ESLint. Needs
// `seikika` (target/debug is used when present), git, and the toolchain regen-evidence.mts
// installs (network on its first run only).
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
const toolchain = path.resolve(values.toolchain ?? '');
const built = path.join(REPO, 'target/debug/seikika');
const SEIKIKA = fs.existsSync(built) ? built : 'seikika';

interface Run {
  code: number;
  out: string;
}

function run(cmd: string, args: string[], cwd: string, { allowFail = false, env = {} }: { allowFail?: boolean; env?: NodeJS.ProcessEnv } = {}): Run {
  try {
    return { code: 0, out: execFileSync(cmd, args, { cwd, encoding: 'utf8', maxBuffer: 64 << 20, stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, ...env } }) };
  } catch (error) {
    const e = error as { status?: number; stdout?: string; stderr?: string; message: string };
    if (!allowFail) throw new Error(`${cmd} ${args.join(' ')}: ${e.stderr || e.message}`);
    return { code: e.status ?? 1, out: `${e.stdout ?? ''}${e.stderr ?? ''}` };
  }
}

const checks: boolean[] = [];
function check(name: string, ok: boolean, detail = ''): void {
  checks.push(ok);
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? `: ${detail}` : ''}`);
}

// 0. A copy of the team's repository, with its dependencies installed.
execFileSync(process.execPath, [path.join(HERE, 'regen-evidence.mts'), '--toolchain', toolchain, '--check'], { stdio: 'inherit' });
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'checkout-'));
const repo = path.join(work, 'checkout');
fs.cpSync(path.join(EXAMPLE, 'fleet/acme/web/checkout'), repo, {
  recursive: true,
  filter: (src) => !src.split(path.sep).includes('.fleet') && !src.endsWith('.fleet.json'),
});
fs.symlinkSync(path.join(toolchain, 'node_modules'), path.join(repo, 'node_modules'));
// Clear the forge's project variables: on GitHub Actions GITHUB_REPOSITORY names this repository.
const env = { CI_PROJECT_PATH: '', GITHUB_REPOSITORY: '' };
const git = (...args: string[]): Run => run('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', ...args], repo);
git('init', '-q', '-b', 'main');
git('remote', 'add', 'origin', 'git@gitlab.acme.example:acme/web/checkout.git');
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
git('add', '-A');
git('commit', '-qm', 'Adopt the front-end lint standard');

interface Score {
  level: string;
  rules?: Record<string, string | { outcome: string }>;
}
// The same id the organization's fleet report uses, from the portal's `project` parameter.
const UNIT = 'unit:acme/web/checkout:.';
function score(): Score {
  const out = run(SEIKIKA, ['report', '.seikika', '-o', 'json'], repo, { env }).out;
  return JSON.parse(out).scores['frontend-lint'][UNIT];
}
function outcomes(s: Score, want: string): string[] {
  return Object.entries(s.rules ?? {})
    .filter(([, o]) => (typeof o === 'string' ? o : o.outcome) === want)
    .map(([r]) => r)
    .sort();
}
const same = (a: string[], b: string[]): boolean => JSON.stringify(a) === JSON.stringify(b);

const before = score();
check('Adopting the standard reports the same level the organization sees', before.level === 'bronze', before.level);
check(
  'The team sees why: errors, no hook, no agent instructions, suppressions',
  same(outcomes(before, 'fail'), ['agents-know-the-command', 'guarded-before-commit', 'measured-clean', 'suppressions-paid-down']),
  outcomes(before, 'fail').join(', '),
);
check(
  "The org rules are read from the team's own --print-config; CI blocking is GitLab's answer, unknown here",
  outcomes(before, 'pass').includes('org-rules') && same(outcomes(before, 'unknown'), ['blocks-ci']),
  `unknown: ${outcomes(before, 'unknown').join(', ')}`,
);
const baseline = run(SEIKIKA, ['report', '.seikika', '--baseline', '.seikika/results.json', '--update'], repo, { env });
check('The first run records a baseline', baseline.code === 0 && fs.existsSync(path.join(repo, '.seikika/results.json')));

// 2. Raise the level, as the package's raise-lint-level skill tells an agent to.
run(path.join(repo, 'node_modules/.bin/eslint'), ['--fix', '.'], repo, { allowFail: true }); // @acme/no-deep-imports fixes itself
const address = path.join(repo, 'src/address.jsx');
fs.writeFileSync(address, fs.readFileSync(address, 'utf8').replace('  const unused = 1;\n', ''));
// The shared CI component: a blocking job that keeps the report and the printed configuration.
fs.writeFileSync(
  path.join(repo, '.gitlab-ci.yml'),
  'include:\n  - component: gitlab.acme.example/acme/platform/ci-components/eslint@3.2.0\nstages: [test]\n',
);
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
check(
  'Only the suppressed legacy-http debt stands between it and gold',
  same(outcomes(after, 'fail'), ['suppressions-paid-down']),
  outcomes(after, 'fail').join(', '),
);
const improved = run(SEIKIKA, ['report', '.seikika', '--baseline', '.seikika/results.json', '--update'], repo, { env });
check('The ratchet records the improvement', improved.code === 0, improved.out.split('\n').find((l) => l.trim()) ?? '');
git('add', '-A');
git('commit', '-qm', 'Raise front-end lint to silver');

// 3. A later change imports a component's internals with a default import, which no fixer can rewrite.
fs.writeFileSync(path.join(repo, 'src/promo.jsx'), "import Banner from '@acme/ui/src/banner/Banner';\n\nexport const Promo = () => <Banner />;\n");
const regressed = run(SEIKIKA, ['report', '.seikika', '--baseline', '.seikika/results.json'], repo, { env, allowFail: true });
check(
  'The ratchet fails the regression',
  regressed.code === 1,
  regressed.out
    .split('\n')
    .filter((l) => /regress|worse|silver|measured/.test(l))
    .slice(0, 2)
    .join(' | '),
);

if (values.keep) console.log(`kept ${repo}`);
else fs.rmSync(work, { recursive: true, force: true });
const failed = checks.filter((ok) => !ok).length;
console.log(`${checks.length - failed} passed, ${failed} failed`);
process.exitCode = failed ? 1 : 0;
