import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { configFacts, minMajor } from '../src/detect.mjs';
import { byUnit, parseReport, relativize } from '../src/measured.mjs';
import { scanProject } from '../src/scan.mjs';

/** Write a throwaway project: {relative path: content}. */
function project(files) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'lint-inventory-'));
  for (const [rel, content] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(root, rel)), { recursive: true });
    fs.writeFileSync(path.join(root, rel), typeof content === 'string' ? content : JSON.stringify(content));
  }
  return root;
}

const units = (records) => Object.fromEntries(records.filter((r) => r.kind === 'lint-unit').map((r) => [r.data.path, r.data]));

test('config facts: flat-config imports and rule levels', () => {
  const facts = configFacts(
    `import acme from '@acme/eslint-config';\nimport ts from 'typescript-eslint/sub';\nexport default [{ rules: { '@acme/no-deep-imports': 'off', 'no-console': ['error', {}] } }];`,
    'eslint-flat',
  );
  assert.deepEqual(facts.configImports, ['@acme/eslint-config', 'typescript-eslint']);
  assert.deepEqual(facts.rulesOff, ['@acme/no-deep-imports']);
  assert.deepEqual(facts.rulesOn, ['no-console']);
});

test('config facts: Oxlint jsPlugins and eslintrc presets', () => {
  assert.deepEqual(configFacts('{"jsPlugins": ["@acme/eslint-plugin"], "rules": {"@acme/no-legacy-http": "error"}}', 'oxlint'), {
    configImports: ['@acme/eslint-plugin'],
    rulesOn: ['@acme/no-legacy-http'],
    rulesOff: [],
  });
  assert.deepEqual(configFacts('{"extends": ["eslint:recommended", "plugin:react/recommended"]}', 'eslintrc').configImports, ['eslint:recommended', 'react']);
});

test('minMajor reads the lowest admitted major', () => {
  assert.equal(minMajor('^10.16.0'), 10);
  assert.equal(minMajor('>=9'), 9);
  assert.equal(minMajor('latest'), null);
});

test('a front-end package with an installed but unconfigured ESLint', () => {
  const root = project({ 'package.json': { dependencies: { react: '^19' }, devDependencies: { eslint: '^9.0.0' } } });
  const u = units(scanProject(root, { path: '.' }, {}))['.'];
  assert.equal(u.frontend, true);
  assert.equal(u.engine, 'eslint');
  assert.equal(u.linterInstalled, true);
  assert.equal(u.configured, false);
  assert.equal(u.measuredBy, 'none');
});

test('a Node tool is not front-end', () => {
  const root = project({ 'package.json': { dependencies: { commander: '^14' } } });
  assert.equal(units(scanProject(root, { path: '.' }, {}))['.'].frontend, false);
});

test('GitLab CI: allow_failure makes the lint job non-blocking', () => {
  const root = project({
    'package.json': { dependencies: { vue: '^3' }, devDependencies: { eslint: '^10' }, scripts: { lint: 'eslint .' } },
    'eslint.config.js': 'export default [];',
    '.gitlab-ci.yml': 'lint:\n  allow_failure: true\n  script:\n    - npx eslint .\nbuild:\n  script:\n    - npm run build\n',
  });
  const u = units(scanProject(root, { path: '.' }, {}))['.'];
  assert.equal(u.ciLints, true);
  assert.equal(u.ciBlocking, false);
  assert.deepEqual(u.ciEvidence, ['.gitlab-ci.yml:4: - npx eslint .']);
});

test('monorepo: a filtered CI command covers only its package; a root config covers the rest', () => {
  const root = project({
    'package.json': { private: true, devDependencies: { eslint: '^10' } },
    'eslint.config.js': "import acme from '@acme/eslint-config'; export default [];",
    'apps/web/package.json': { dependencies: { react: '^19' } },
    'apps/admin/package.json': { dependencies: { react: '^19' } },
    '.gitlab-ci.yml': 'lint:\n  script:\n    - pnpm --filter ./apps/web exec eslint .\n',
  });
  const u = units(scanProject(root, { path: '.' }, {}));
  assert.equal(u['apps/web'].ciLints, true);
  assert.equal(u['apps/admin'].ciLints, false);
  assert.equal(u['apps/admin'].config, 'eslint.config.js');
  assert.deepEqual(u['apps/admin'].configImports, ['@acme/eslint-config']);
});

test('hooks and agent instructions', () => {
  const root = project({
    'package.json': { dependencies: { react: '^19' }, 'lint-staged': { '*.js': 'eslint --fix' } },
    '.husky/pre-commit': 'npx lint-staged\n',
    'AGENTS.md': 'Run `npm run lint` before handing off.\n',
  });
  const u = units(scanProject(root, { path: '.' }, {}))['.'];
  assert.equal(u.hook, 'husky');
  assert.equal(u.hookLints, true);
  assert.equal(u.agentDocsNameLint, true);
});

test('ESLint JSON: inline directives count, bulk suppressions do not', () => {
  const report = parseReport(
    JSON.stringify([
      {
        filePath: '/builds/acme/web/app/src/a.js',
        messages: [{ ruleId: 'no-undef', severity: 2 }, { ruleId: 'prefer-const', severity: 1 }],
        suppressedMessages: [
          { ruleId: 'no-console', severity: 2, suppressions: [{ kind: 'directive' }] },
          { ruleId: 'no-alert', severity: 2, suppressions: [{ kind: 'file' }] },
        ],
      },
    ]),
    'acme/web/app',
  );
  assert.equal(report.format, 'eslint-json');
  assert.deepEqual(report.files, ['src/a.js']);
  assert.deepEqual(byUnit(report, ['']).get(''), { files: 1, errors: 1, warnings: 1, suppressed: 1, rules: { 'no-undef': 1, 'prefer-const': 1 } });
});

test('Oxlint JSON: plugin(rule) codes become ESLint rule ids; a clean run counts its files', () => {
  const dirty = parseReport(
    JSON.stringify({ diagnostics: [{ code: '@acme(no-legacy-http)', severity: 'error', filename: 'src/x.js' }, { code: 'eslint(no-unused-vars)', severity: 'warning', filename: 'src/x.js' }], number_of_files: 3 }),
    'acme/labs/w',
  );
  assert.deepEqual(dirty.findings.map((f) => f.rule), ['@acme/no-legacy-http', 'no-unused-vars']);
  const clean = parseReport(JSON.stringify({ diagnostics: [], number_of_files: 4 }), 'acme/labs/w');
  assert.equal(byUnit(clean, ['']).get('').files, 4);
});

test('Code Quality and SARIF reports', () => {
  const cq = parseReport(JSON.stringify([{ check_name: 'format', severity: 'critical', location: { path: 'src/a.jsx', lines: { begin: 1 } } }]), 'p');
  assert.equal(cq.format, 'codequality');
  assert.equal(cq.findings[0].severity, 'error');
  const empty = parseReport('[]', 'p');
  assert.deepEqual(byUnit(empty, ['', 'apps/web']).get(''), { files: 0, errors: 0, warnings: 0, suppressed: 0, rules: {} }, 'a clean Code Quality run measures its directory');
  const sarif = parseReport(
    JSON.stringify({ version: '2.1.0', runs: [{ results: [{ ruleId: 'r', level: 'warning', suppressions: [{ kind: 'inSource' }], locations: [{ physicalLocation: { artifactLocation: { uri: 'src/b.js' } } }] }] }] }),
    'p',
  );
  assert.equal(sarif.findings[0].suppressed, true);
});

test('relativize maps runner paths and refuses paths outside the project', () => {
  assert.equal(relativize('/builds/acme/web/app/src/a.js', 'acme/web/app'), 'src/a.js');
  assert.equal(relativize('/home/me/elsewhere/a.js', 'acme/web/app'), null);
  assert.equal(relativize('./src/a.js', 'acme/web/app', 'apps/web'), 'apps/web/src/a.js');
});

test('a fleet project that could not be read yields only its project record', () => {
  const root = project({});
  const records = scanProject(root, { id: 9, path: 'g/p', status: 'error', error: '403' }, {});
  assert.equal(records.length, 1);
  assert.equal(records[0].data.status, 'error');
});

test('a checkout names its project from the origin remote', async () => {
  const { projectPath } = await import('../src/scan.mjs');
  const { execFileSync } = await import('node:child_process');
  const root = project({ 'package.json': {} });
  const saved = [process.env.CI_PROJECT_PATH, process.env.GITHUB_REPOSITORY];
  delete process.env.CI_PROJECT_PATH;
  delete process.env.GITHUB_REPOSITORY;
  try {
    assert.equal(projectPath(root), '.');
    execFileSync('git', ['init', '-q'], { cwd: root });
    execFileSync('git', ['remote', 'add', 'origin', 'git@gitlab.example.com:acme/web/checkout.git'], { cwd: root });
    assert.equal(projectPath(root), 'acme/web/checkout');
    execFileSync('git', ['remote', 'set-url', 'origin', 'https://gitlab.example.com/acme/data/analytics'], { cwd: root });
    assert.equal(projectPath(root), 'acme/data/analytics');
  } finally {
    if (saved[0] !== undefined) process.env.CI_PROJECT_PATH = saved[0];
    if (saved[1] !== undefined) process.env.GITHUB_REPOSITORY = saved[1];
  }
});

test('a report that is an array of non-objects is invalid, not a crash', () => {
  assert.equal(parseReport('[1]', 'p').format, 'invalid');
  assert.equal(parseReport('[null]', 'p').format, 'invalid');
});

test('fleet projects under a group named build or dist are still found', async () => {
  const { fleetProjects } = await import('../src/scan.mjs');
  const root = project({ 'acme/build/tools/.fleet.json': {}, 'acme/web/app/.fleet.json': {}, 'acme/web/app/node_modules/x/.fleet.json': {} });
  assert.deepEqual(fleetProjects(root), ['acme/build/tools', 'acme/web/app']);
});

test('an artifact error keeps the files and explains the missing result', () => {
  const root = project({ 'package.json': { devDependencies: { eslint: '^10.0.0', vite: '^7.0.0' } }, 'eslint.config.js': 'export default [];' });
  const records = scanProject(root, { id: 3, path: 'g/p', status: 'mirrored', artifactError: 'HTTP 403 reading pipelines', artifacts: [] }, {});
  const project_ = records.find((r) => r.kind === 'lint-project').data;
  assert.equal(project_.status, 'mirrored');
  assert.ok(project_.evidence.includes('artifacts: HTTP 403 reading pipelines'));
  assert.equal(units(records)['.'].measureError, 'HTTP 403 reading pipelines');
});
