#!/usr/bin/env node
// Writes tests/fleet/: one small project per rule edge the package's tests pin down. Run it, then
// regenerate the fixtures from the result (see tests/README.md); `--check` fails if either is stale.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const INVENTORY = path.resolve(HERE, '../../../npm/lint-inventory/bin/lint-inventory.mjs');
const REV = 'a'.repeat(40);
const OLD = 'b'.repeat(40);

const react = { react: '^19.2.0', 'react-dom': '^19.2.0', vite: '^8.0.0' };
const clean = (p, files) => JSON.stringify(files.map((f) => ({ filePath: `/builds/${p}/${f}`, messages: [], suppressedMessages: [] })), null, 2);
const ci = 'include:\n  - component: gitlab.example.com/t/ci-components/eslint@1.0.0\n';
const acmeConfig = "import acme from '@acme/eslint-config';\n\nexport default [...acme.recommended];\n";

// [id, path, files, {artifacts: [[job, file, body, revision]], status, error}]
const projects = [
  [1, 't/gold', {
    'package.json': { dependencies: react, devDependencies: { eslint: '^10.0.0', '@acme/eslint-config': '^3.0.0', husky: '^9', 'lint-staged': '^16' }, scripts: { lint: 'eslint .' }, 'lint-staged': { '*.jsx': 'eslint --fix' } },
    'eslint.config.js': acmeConfig,
    '.gitlab-ci.yml': ci,
    '.husky/pre-commit': 'npx lint-staged\n',
    'AGENTS.md': 'Run `npm run lint` before handing off.\n',
  }, { artifacts: [['eslint', 'eslint-report.json', clean('t/gold', ['src/app.jsx']), REV]] }],
  [2, 't/unconfigured', {
    'package.json': { dependencies: react, devDependencies: { eslint: '^10.0.0' } },
  }],
  [3, 't/eslintrc', {
    'package.json': { dependencies: react, devDependencies: { eslint: '^8.57.0' }, scripts: { lint: 'eslint src' } },
    '.eslintrc.json': '{ "extends": ["eslint:recommended"] }\n',
  }],
  [4, 't/biome', {
    'package.json': { dependencies: react, devDependencies: { '@biomejs/biome': '2.6.10' }, scripts: { lint: 'biome ci .' } },
    'biome.json': '{ "linter": { "enabled": true } }\n',
    '.gitlab-ci.yml': 'biome:\n  script:\n    - npx biome ci . --reporter=gitlab --colors=off > gl-code-quality.json\n',
    'lefthook.yml': 'pre-commit:\n  commands:\n    lint:\n      run: npx biome check {staged_files}\n',
    'AGENTS.md': 'Run `npm run lint` before handing off.\n',
  }, { artifacts: [['biome', 'gl-code-quality.json', '[]', REV]] }],
  [5, 't/oxlint', {
    'package.json': { dependencies: react, devDependencies: { oxlint: '^1.96.0' }, scripts: { lint: 'oxlint' } },
    '.oxlintrc.json': '{ "jsPlugins": ["@acme/eslint-plugin"], "rules": { "@acme/no-legacy-http": "error" } }\n',
    '.gitlab-ci.yml': 'oxlint:\n  script:\n    - npx oxlint --format=json > oxlint-report.json\n',
  }, { artifacts: [['oxlint', 'oxlint-report.json', JSON.stringify({ diagnostics: [], number_of_files: 2 }), REV]] }],
  [6, 't/rules-off', {
    'package.json': { dependencies: react, devDependencies: { eslint: '^10.0.0', '@acme/eslint-config': '^3.0.0' }, scripts: { lint: 'eslint .' } },
    'eslint.config.js': "import acme from '@acme/eslint-config';\n\nexport default [...acme.recommended, { rules: { '@acme/no-legacy-http': 'off' } }];\n",
    '.gitlab-ci.yml': 'lint:\n  allow_failure: true\n  script:\n    - npx eslint --format json --output-file eslint-report.json .\n',
    'eslint-suppressions.json': JSON.stringify({ 'src/a.jsx': { 'no-unused-vars': { count: 2 } } }),
  }, { artifacts: [['lint', 'eslint-report.json', JSON.stringify([{ filePath: '/builds/t/rules-off/src/a.jsx', messages: [{ ruleId: 'no-undef', severity: 2 }], suppressedMessages: [] }]), OLD]] }],
  [7, 't/unread', {}, { status: 'error', error: '403 Forbidden' }],
  [8, 't/release-bot', { 'package.json': { dependencies: { commander: '^14.0.0' } } }],
  [9, 't/catalog', {
    'package.json': { dependencies: react, devDependencies: { eslint: 'catalog:' } },
    'eslint.config.js': 'export default [];\n',
  }],
];

function write(root) {
  for (const [id, p, files, opts = {}] of projects) {
    const dir = path.join(root, p);
    fs.mkdirSync(dir, { recursive: true });
    for (const [rel, body] of Object.entries(files)) {
      fs.mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
      fs.writeFileSync(path.join(dir, rel), typeof body === 'string' ? body : `${JSON.stringify(body, null, 2)}\n`);
    }
    const artifacts = (opts.artifacts ?? []).map(([job, file, body, revision]) => {
      const rel = `.fleet/artifacts/${job}/${file}`;
      fs.mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
      fs.writeFileSync(path.join(dir, rel), `${body}\n`);
      return { job, file: rel, revision, base: '' };
    });
    const status = opts.status ?? 'mirrored';
    const meta = { id, path: p, defaultBranch: 'main', revision: status === 'mirrored' ? REV : null, webUrl: `https://gitlab.example.com/${p}`, status, error: opts.error ?? null, artifacts };
    fs.writeFileSync(path.join(dir, '.fleet.json'), `${JSON.stringify(meta, null, 2)}\n`);
  }
}

function build(dir) {
  fs.rmSync(path.join(dir, 'fleet'), { recursive: true, force: true });
  write(path.join(dir, 'fleet'));
  const ndjson = execFileSync(process.execPath, [INVENTORY, 'scan', path.join(dir, 'fleet'), '--fleet'], { encoding: 'utf8' });
  // One test portal per linter policy over the same fleet (one portal cannot include the package
  // twice over the same records: entity ids would collide), each with its own fixture copy.
  for (const sub of ['', 'eslint-only', 'any-compatible', 'defaults']) {
    fs.mkdirSync(path.join(dir, sub, 'fixtures'), { recursive: true });
    fs.writeFileSync(path.join(dir, sub, 'fixtures', 'frontend-lint.ndjson'), ndjson);
  }
}

if (process.argv.includes('--check')) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'frontend-lint-tests-'));
  build(tmp);
  const diff = execFileSync('sh', ['-c', `diff -r "${tmp}/fleet" "${HERE}/fleet" && for d in . eslint-only any-compatible defaults; do diff "${tmp}/$d/fixtures/frontend-lint.ndjson" "${HERE}/$d/fixtures/frontend-lint.ndjson" || exit 1; done && echo same`], { encoding: 'utf8' }).trim();
  fs.rmSync(tmp, { recursive: true, force: true });
  console.log(diff === 'same' ? 'tests/fleet and tests/fixtures are current' : diff);
} else {
  build(HERE);
  console.log(`wrote ${projects.length} projects and their fixtures`);
}
