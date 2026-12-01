// A consumer of the public coverage JSON. Run at the checkout root with the
// two upstream tools installed in a separate npm prefix (see README).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { relative, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [reportPath, prefix] = process.argv.slice(2);
const report = JSON.parse(readFileSync(reportPath, 'utf8'));
assert.equal(report.format, 'seikika-standards-coverage/v1');
assert.equal(report.policy?.portal, 'seikika');
assert.ok(report.evidence?.digest);
const fromPilot = createRequire(resolve(prefix, 'package.json'));
const { NpmPackageJsonLint } = fromPilot('npm-package-json-lint');
const { default: stylelint } = await import(pathToFileURL(fromPilot.resolve('stylelint')));
const targets = tool => report.files.filter(row => row.recommendations.includes(tool));
const packages = targets('npm-package-json-lint').filter(row =>
  row.observations.some(o => o.scorecard === 'maintainer-package'));
const css = targets('stylelint').map(row => row.path).filter(path => path.endsWith('.css'));
assert.ok(packages.length && css.length, 'expected npm and CSS recommendations');

const packageRules = Object.fromEntries([
  'no-duplicate-properties', 'no-repeated-dependencies', 'dependencies-type',
  'devDependencies-type', 'name-format', 'private-type',
].map(rule => [rule, 'error']));
const config = { rules: packageRules };
const pkg = new NpmPackageJsonLint({
  config, patterns: packages.map(row => './' + row.path),
}).lint();
assert.deepEqual(pkg.results.map(r => relative('.', r.filePath)).sort(), packages.map(r => r.path).sort());
assert.equal(pkg.ignoreCount, 0);

const cssConfig = { rules: {
  'color-no-invalid-hex': true, 'declaration-block-no-duplicate-properties': true,
  'property-no-unknown': true, 'no-duplicate-selectors': true,
} };
const styles = await stylelint.lint({ files: css, config: cssConfig });
assert.deepEqual(styles.results.map(r => relative('.', r.source)).sort(), css.sort());
assert.ok(styles.results.every(r => !r.ignored && !r.invalidOptionWarnings.length));

// Challenge both tools with a known violation. No repository file is edited.
const duplicate = new NpmPackageJsonLint({
  config, packageJsonFilePath: 'package.json',
  packageJsonObject: { name: 'demo', dependencies: { a: '1' }, devDependencies: { a: '2' } },
}).lint();
assert.ok(duplicate.results[0].issues.some(i => i.lintId === 'no-repeated-dependencies'));
const invalid = await stylelint.lint({ code: '.sample { color: #12xy; }', config: cssConfig });
assert.ok(invalid.results[0].warnings.some(w => w.rule === 'color-no-invalid-hex'));

console.log(JSON.stringify({
  snapshot: report.evidence.snapshot,
  packages: { checked: pkg.results.length, errors: pkg.errorCount, warnings: pkg.warningCount },
  css: { checked: styles.results.length, findings: styles.results.flatMap(r =>
    r.warnings.map(w => ({ path: relative('.', r.source), line: w.line, rule: w.rule }))) },
  detectedControls: ['no-repeated-dependencies', 'color-no-invalid-hex'],
}, null, 2));
