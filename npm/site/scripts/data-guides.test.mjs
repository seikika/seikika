// The public contract is the command catalog. A new input option needs a
// deliberate reader journey and a reference, even if help is generated.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { requirements, releaseProvides, starterTools } from '../src/lib/doc-availability.mjs';

const site = fileURLToPath(new URL('../src/', import.meta.url));
const catalog = JSON.parse(readFileSync(join(site, 'data/cli-catalog.fingerprint.json')));
const read = file => readFileSync(join(site, 'content/docs/data', file), 'utf8');

// Each row names the task and lookup page for a family. The tutorial and
// architecture map share the same running example across those tasks.
const journeys = [
  ['collect', 'formats', 'observations observation-state observations-sha256 collection capture-observations'],
  ['snapshots', 'formats', 'capture-inputs replay-inputs input-stores dataset inputs-sha256 input-state max-input-age export-dataset dataset-issuer dataset-scope dataset-id dataset-plan'],
  ['collect', 'plan', 'plan-inputs input-plan input-cache'],
  ['share', 'origins', 'dataset-origin'],
  ['trust', 'grants', 'dataset-grants'],
  ['workers', 'protocol', 'input-workers'],
  ['refresh', 'derivation', 'SEIKIKA_DERIVATION'],
];

function validate(commands, page) {
  const index = page('index.mdx');
  assert.match(index, /requires:.*distributed-inputs/);
  const covered = new Set();
  for (const [task, reference, keys] of journeys) {
    for (const slug of [task, reference, 'learn', 'model', 'changes', 'diagnose', 'compatibility']) {
      const text = page(slug + '.md');
      assert.match(text, /requires:.*distributed-inputs/, slug + ' needs the release gate');
      assert.ok(index.includes('(/data/' + slug + '/)'), 'Missing route to ' + slug);
    }
    assert.ok(page(task + '.md').match(new RegExp('[(]/data/' + reference + '/[)#]')), task + ' needs ' + reference);
    for (const name of keys.split(' ')) {
      const spelling = name.startsWith('SEIKIKA_') ? name : '--' + name;
      assert.ok(page(reference + '.md').match(new RegExp(spelling + '(?![a-z0-9-])')), reference + ' must document ' + spelling);
      covered.add(name);
    }
  }
  for (const command of commands.filter(c => ['report', 'assess check', 'assess brief'].includes(c.name))) {
    for (const { long } of command.args) {
      if (long && /(^|-)(inputs?|observations?|dataset|collection)(-|$)/.test(long)) {
        assert.ok(covered.has(long), 'Unmapped data option --' + long);
      }
    }
  }
}
test('every data journey has a task, lookup, explanation and runnable tutorial', () => {
  validate(catalog.commands, read);
});
test('a new data option or lost reader route breaks coverage', () => {
  assert.throws(() => validate(catalog.commands, id => read(id).replaceAll('--dataset`', '--dataset-other`')), /must document --dataset/);
  assert.throws(() => validate([{name:'report', args:[{long:'input-future'}]}], read), /Unmapped data option/);
  assert.throws(() => validate(catalog.commands, id => read(id).replaceAll('(/data/plan/)', '')), /Missing route to plan/);
});
test('the data collection guides stay in Next until the CLI supports the new workflows', () => {
  const keys = requirements('data', ['distributed-inputs']);
  const release = { version: '0.15.0', binaries: starterTools };
  assert.equal(releaseProvides({ ...release, version: '0.14.9' }, keys), false);
  assert.equal(releaseProvides(release, keys), true);
  assert.equal(releaseProvides({ ...release, binaries: [] }, keys), false);
});

// Exercise the checkout on Linux in the Pages build. Only run known fixtures,
// never a shell block extracted from a page. Simulators check the rendered UI.
const root = resolve(site, '../../..');
const source = process.env.SEIKIKA_BIN;
function example(binary, script, args = [], exit = 0) {
  const result = spawnSync('python3', ['-B', 'examples/' + script, ...args], {
    cwd: root, encoding: 'utf8', timeout: 90000,
    env: { PATH: dirname(resolve(binary)) + ':' + process.env.PATH },
  });
  if (result.error) throw result.error;
  assert.equal(result.status, exit, result.stdout + result.stderr);
  return result.stdout;
}

if (process.platform === 'linux' && source) {
  test('the collection tutorial reproduces the SQL results and rejects the wrong state', () => {
    const run = (...args) => example(source, 'input-workers/lab.py', args);
    const output = run('all', '--consumers', '5');
    assert.match(output, /second checkout replayed the export/);
    assert.match(output, /2 inventory SELECTs across both attempts/);
    assert.match(output, /passes at root and fails in billing/);
    const tier = run('sql', '--tier', '2');
    const [first] = output.match(/^sql: project:api .*$/m);
    const [benchmark] = output.match(/^benchmark: .*\ninventory SELECTs: .*$/m);
    assert.ok(read('learn.md').includes(first + '\n' + tier));
    assert.ok(read('learn.md').includes(benchmark));
    assert.ok(read('diagnose.md').includes(example(source, 'input-workers/lab.py', ['sql', '--wrong-state'], 2)));
  });
  test('the signing and refresh exercises match the guide', () => {
    assert.match(example(source, 'input-workers/sign.py'), /revoked key/);
    const counter = example(source, 'input-workers/refresh.py');
    assert.match(counter, /full and verify agree/);
    assert.ok(read('changes.md').includes(counter));
  });
  test('the source CLI accepts v1 and rebuilds a federated snapshot', () => {
    example(source, 'portable-observations/smoke.py');
    example(source, 'portable-observations/federation.py');
    example(source, 'portable-datasets/demo.py');
  });
}
