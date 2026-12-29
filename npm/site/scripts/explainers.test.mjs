// The explainers' data rules, each with a case that must fail. The build runs this before the generators.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { checkBoundary, coreCrates, openCapabilities, placeCore } from './architecture-data.mjs';
import { carryOver, guideSteps, inline, verdict } from './backstage-move-data.mjs';
import { flowLayout } from '../../ui-kit/src/flow-map.ts';

const crate = (name, ...deps) => ({ name, dependencies: deps.map(d => typeof d === 'string' ? { name: d, kind: null } : d) });
const load = file => JSON.parse(readFileSync(new URL(`../src/data/${file}`, import.meta.url), 'utf8'));

test('the core is what serving a portal links, without test dependencies or outside crates', () => {
  const packages = [crate('seikika-serve', 'seikika-api', 'serde', { name: 'seikika-connector-x', kind: 'dev' }),
    crate('seikika-api', 'seikika-model'), crate('seikika-model'), crate('seikika-connector-x', 'seikika-model'),
    crate('seikika-cli', 'seikika-serve')];
  assert.deepEqual(coreCrates(packages), ['seikika-api', 'seikika-model', 'seikika-serve']);
});

test('a server crate that depends on a capability fails', () => {
  const packages = [crate('seikika-serve', 'seikika-api'), crate('seikika-api', 'seikika-serve')];
  assert.throws(() => coreCrates(packages), /seikika-api depends on seikika-serve/);
});

test('a capability that the rest of its crate can name fails', () => {
  assert.deepEqual(openCapabilities('mod documents;\nuse crate::x;\npub(crate) fn all() {}\n'), []);
  assert.deepEqual(openCapabilities('pub(crate) mod documents;\npub mod panels;\npub use workloads::Live;\n'), ['documents', 'panels', 'workloads::Live']);
});

test('a connector, a surface or the command line linked into the core fails', () => {
  checkBoundary(['seikika-serve', 'seikika-connect', 'seikika-connect-core']);
  assert.throws(() => checkBoundary(['seikika-serve', 'seikika-connector-github']), /programs of their own/);
  assert.throws(() => checkBoundary(['seikika-surface-port']), /programs of their own/);
  assert.throws(() => checkBoundary(['seikika-serve', 'seikika-cli']), /programs of their own/);
});

test('every core crate and server module needs exactly one part', () => {
  const core = ['seikika-api', 'seikika-store'];
  placeCore([{ id: 'a', crates: ['seikika-store'], api: ['reads'] }], core, ['reads']);
  assert.throws(() => placeCore([{ id: 'a', api: ['reads'] }], core, ['reads']), /no part has the crate seikika-store/);
  assert.throws(() => placeCore([{ id: 'a', crates: ['seikika-store'], api: ['reads'] }], core, ['reads', 'jenkins']), /server module jenkins/);
  assert.throws(() => placeCore([{ id: 'a', crates: ['seikika-store'] }, { id: 'b', crates: ['seikika-store'], api: ['reads'] }], core, ['reads']), /is in "a" and in "b"/);
  assert.throws(() => placeCore([{ id: 'a', crates: ['seikika-store', 'seikika-gone'], api: ['reads'] }], core, ['reads']), /seikika-gone, which is not in the core/);
});

test('the guide’s answers map to one verdict each, and new wording stops the build', () => {
  assert.equal(verdict('Yes, without `spec.type`'), 'arrives');
  assert.equal(verdict('If you map them'), 'work');
  assert.equal(verdict('Changed'), 'work');
  assert.equal(verdict('No'), 'none');
  assert.throws(() => verdict('Not yet'), /cannot place/);
});

test('table cells keep links and code, and refuse other Markdown', () => {
  assert.deepEqual(inline('Use `a` in [step 4](#4-keep).'), [{ text: 'Use ' }, { text: 'a', code: true }, { text: ' in ' },
    { text: 'step 4', href: '/operators/migrate-from-backstage/#4-keep' }, { text: '.' }]);
  assert.throws(() => inline('**bold**'), /cannot show/);
  assert.throws(() => carryOver('## Another section\n'), /no "Check what carries over"/);
});

test('a guide step without a stage fails, and so does a stage without a step', () => {
  const guide = '## 1. Give Seikika a token\n\n## 2. Create the portal\n';
  assert.equal(guideSteps(guide, [{ guide: [1, 2] }])[1].href, '/operators/migrate-from-backstage/#2-create-the-portal');
  assert.throws(() => guideSteps(guide, [{ guide: [1] }]), /missing 2/);
  assert.throws(() => guideSteps(guide, [{ guide: [1, 2, 3] }]), /unknown 3/);
});

test('each picture’s arrows and notes name places that it has', () => {
  const flow = load('portal-flow.json'), move = load('backstage-move.json');
  for (const [nodes, steps] of [...flow.journeys.map(j => [flow.nodes, j.steps]), [move.nodes, move.stages]]) {
    const ids = new Set(nodes.map(n => n.id));
    for (const step of steps) {
      flowLayout(nodes, step.edges, 'wide');
      for (const id of [...Object.keys(step.details), ...(step.off ?? [])]) assert.ok(ids.has(id), `${step.title}: ${id}`);
    }
    assert.equal(new Set(steps.map(s => s.title)).size, steps.length, 'step titles differ');
  }
});
