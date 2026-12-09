// Build the publishing playground and verify the example with its browser engine.
// --check-native additionally compares both artifacts with the CLI, byte for byte.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { instantiate } from '../src/lib/wasm.mjs';
import { buildWasm } from './wasm-build.mjs';

const site = fileURLToPath(new URL('../', import.meta.url));
const repo = join(site, '../..');
const example = join(repo, 'examples/standards-playground');
const asset = join(site, 'public/standards/seikika-standards.wasm');
const wasm = process.env.SEIKIKA_STANDARDS_WASM ??
  buildWasm(repo, 'seikika-standards-wasm', 'SEIKIKA_STANDARDS_WASM');
const engine = await instantiate(readFileSync(wasm));
const load = file => readFileSync(join(example, file), 'utf8');
const source = { manifest: load('seikika.yaml'), recipe: load('recipe.json'), guide: load('README.md') };
const [fixture] = JSON.parse(load('receipt-records.json'));
const content = load(fixture.path);
const observedLines = content ? content.replace(/\r?\n$/, '').split('\n').length : 0;
assert.equal(observedLines, fixture.lines, 'fixture matches the Python sample');
const hash = createHash('sha256').update(content).digest('hex');
const record = {
  connector: 'workspace', kind: 'receipt-file', external_id: fixture.id,
  data: { ...fixture, hash },
};
const compile = edits => engine.call('compile', { ...source, ...edits, record });
const initial = compile();
const revised = compile({ manifest: source.manifest.replace('entity.lines <= 2', 'entity.lines <= 3') });
assert.equal(initial.score.rules['line-limit'], 'fail');
assert.equal(revised.score.rules['line-limit'], 'pass');
const editedGuide = compile({ guide: source.guide.replace('total must be 5', 'expected total is 5') });
for (const key of ['skill', 'reviewRule']) {
  assert.match(initial[key], /entity\.lines <= 2/);
  assert.match(revised[key], /entity\.lines <= 3/);
  assert.match(editedGuide[key], /expected total is 5/);
}
assert.throws(() => compile({ manifest: 'scorecards: [' }), /seikika.yaml/);
assert.throws(() => compile({ guide: '# No section' }), /missing guide heading/);
assert.throws(() => compile({ recipe: '{' }), /recipe.json/);

if (process.argv.includes('--check-native')) {
  const cli = process.env.SEIKIKA_CLI ?? join(repo, 'target/debug/seikika');
  for (const [key, format] of [['skill', 'skill'], ['reviewRule', 'review-rule']]) {
    const output = execFileSync(cli, ['skills', 'compile', 'recipe.json', '--format', format], {
      cwd: example, encoding: 'utf8',
    });
    assert.equal(initial[key], output, format);
  }
  console.log('standards playground: both artifacts match the native CLI byte for byte');
}
mkdirSync(join(site, 'public/standards'), { recursive: true });
mkdirSync(join(site, '.generated'), { recursive: true });
copyFileSync(wasm, asset);
writeFileSync(join(site, '.generated/standards.json'), JSON.stringify({ source, record, initial }));
console.log('standards playground: checked both artifacts, replayed the fixture and rejected invalid inputs');
