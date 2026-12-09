// Run directly with node --test after building the docs' tiny Rust module.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { advance, examples, initial } from '../../npm/site/public/action-playground/lab.mjs';

const wasm = process.env.SEIKIKA_TEST_ACTION_WASM || new URL('../../npm/site/public/action-playground/rules.wasm', import.meta.url);
const { instance } = await WebAssembly.instantiate(await readFile(wasm));
const rules = instance.exports;
function run(id, events) {
  let state = initial();
  for (const event of events.split(' ')) state = advance(rules, examples[id], state, event).state;
  return state;
}
const request = 'preview submit approve finish';
test('an executor report and a separate fix leave the proposal uncredited', () => {
  const s = run('fix', request + ' manual refresh');
  assert.equal(s.phase, 'proposed');
  assert.equal(s.seen, true);
  assert.equal(s.merged, false);
});
test('merged, observed remediation succeeds', () => {
  assert.equal(run('fix', request + ' merge refresh').phase, 'verified');
});
test('expired confirmation and changed approval refuse dispatch', () => {
  for (const [events, phase] of [['preview wait submit', 'expired'], ['preview submit edit approve', 'stale']]) {
    const s = run('fix', events);
    assert.equal(s.phase, phase);
    assert.equal(s.dispatches, 0);
  }
});
test('database provisioning waits for a usable binding', () => {
  const create = 'preview submit finish first refresh';
  assert.equal(run('database', create).phase, 'verifying');
  assert.equal(run('database', create + ' second refresh').phase, 'verified');
});
test('rollback waits for the requested release as well as healthy traffic', () => {
  const release = request + ' second refresh';
  assert.equal(run('rollback', release).phase, 'verifying');
  assert.equal(run('rollback', release + ' first refresh').phase, 'verified');
});

// These histories stay outside the public assets. Their expected outcomes are test data.
const histories = [
  ['fix', 'preview wait submit preview submit approve finish merge refresh', 'verified', 1],
  ['fix', 'preview submit edit approve preview submit approve finish manual refresh', 'proposed', 1],
  ['fix', request + ' refresh refresh refresh', 'proposed', 1],
  ['fix', request + ' manual merge refresh', 'verified', 1],
  ['database', 'preview wait submit', 'expired', 0],
  ['database', 'first second preview submit finish refresh', 'unverified', 1],
  ['database', 'preview submit finish refresh refresh', 'verifying', 1],
  ['database', 'first preview submit second finish refresh', 'verified', 1],
  ['database', 'preview submit first second finish refresh', 'verified', 1],
  ['rollback', 'preview submit edit approve', 'stale', 0],
  ['rollback', 'first second preview submit approve finish refresh', 'unverified', 1],
  ['rollback', 'second preview submit approve first finish refresh', 'verified', 1],
  ['rollback', request + ' first refresh refresh', 'verifying', 1],
];
for (const [id, sequence, phase, dispatches] of histories) {
  test(id + ': ' + sequence, () => {
    const s = run(id, sequence);
    assert.equal(s.phase, phase);
    assert.equal(s.dispatches, dispatches);
  });
}

test('confirmation window includes exactly 600s of age and at most 60s forward skew', () => {
  const issued = 1000;
  for (let offset = -100; offset <= 650; offset++) {
    assert.equal(Boolean(rules.token_valid(issued, issued + offset)), offset >= -60 && offset <= 600, String(offset));
  }
});
test('refuse out-of-order or duplicate commands without mutating the supplied state', () => {
  for (const [id, sequence, refused] of [
    ['fix', 'preview', 'approve'], ['fix', request, 'approve'],
    ['fix', request + ' merge refresh', 'submit'], ['database', 'preview submit', 'submit'],
    ['database', 'preview submit', 'second'], ['rollback', 'preview submit edit approve', 'finish'],
  ]) {
    const s = run(id, sequence);
    const saved = structuredClone(s);
    assert.throws(() => advance(rules, examples[id], s, refused), /unavailable/);
    assert.deepEqual(s, saved);
  }
});

test('all interleavings of job completion, release delivery and health sampling', () => {
  function visit(events, remaining) {
    if (remaining.length) {
      for (const event of remaining) visit([...events, event], remaining.filter(e => e !== event));
      return;
    }
    // Insert refreshes at each possible subset of the steps that follow job completion.
    for (let mask = 0; mask < 8; mask++) {
      let s = run('rollback', 'preview submit approve');
      let delivered = false, healthy = false, finished = false;
      for (const [index, event] of events.entries()) {
        delivered ||= event === 'first';
        healthy ||= event === 'second';
        finished ||= event === 'finish';
        s = advance(rules, examples.rollback, s, event).state;
        if (finished && mask & (1 << index)) {
          s = advance(rules, examples.rollback, s, 'refresh').state;
          assert.equal(s.phase, delivered && healthy ? 'verified' : 'verifying');
        } else {
          assert.notEqual(s.phase, 'verified');
        }
      }
      if (s.phase !== 'verified') s = advance(rules, examples.rollback, s, 'refresh').state;
      assert.equal(s.phase, 'verified');
      assert.equal(s.dispatches, 1);
    }
  }
  visit([], ['first', 'second', 'finish']);
});
test('a deployment or healthy probe for v41 cannot verify an approved v40 rollback', () => {
  for (const [before, after] of [['first', 'second'], ['second', 'first'], ['first second', 'first']]) {
    const sequence = before + ' preview submit edit approve preview submit approve finish ' + after + ' refresh';
    const s = run('rollback', sequence);
    assert.equal(s.phase, 'verifying');
    assert.equal(s.seen, false);
    const missing = after === 'first' ? 'second' : 'first';
    assert.equal(run('rollback', sequence + ' ' + missing + ' refresh').phase, 'verified');
  }
});
