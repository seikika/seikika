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
const proposal = 'preview submit finish';
test('an executor report and a separate fix leave the proposal uncredited', () => {
  const s = run('fix', proposal + ' manual refresh');
  assert.equal(s.phase, 'proposed');
  assert.equal(s.seen, true);
  assert.equal(s.merged, false);
});
test('merged, observed remediation succeeds', () => {
  assert.equal(run('fix', proposal + ' merge refresh').phase, 'succeeded');
});
test('expired confirmation and changed approval refuse dispatch', () => {
  for (const [events, phase] of [['preview wait submit', 'expired'], ['preview submit edit approve', 'failed']]) {
    const s = run('rollback', events);
    assert.equal(s.phase, phase);
    assert.equal(s.dispatches, 0);
  }
});
test('database provisioning waits for a usable binding', () => {
  const create = 'preview submit finish first refresh';
  assert.equal(run('database', create).phase, 'verifying');
  assert.equal(run('database', create + ' second refresh').phase, 'succeeded');
});
test('rollback waits for the requested release as well as healthy traffic', () => {
  const release = request + ' second refresh';
  assert.equal(run('rollback', release).phase, 'verifying');
  assert.equal(run('rollback', release + ' first refresh').phase, 'succeeded');
});

// These histories stay outside the public assets. Their expected outcomes are test data.
const histories = [
  ['fix', 'preview wait submit preview submit finish merge refresh', 'succeeded', 1],
  ['rollback', 'preview submit edit approve preview submit approve finish first refresh', 'verifying', 1],
  ['fix', proposal + ' refresh refresh refresh', 'proposed', 1],
  ['fix', proposal + ' manual merge refresh', 'succeeded', 1],
  ['database', 'preview wait submit', 'expired', 0],
  ['database', 'first second preview submit finish refresh', 'unverified', 1],
  ['database', 'preview submit finish refresh refresh', 'verifying', 1],
  ['database', 'first preview submit second finish refresh', 'succeeded', 1],
  ['database', 'preview submit first second finish refresh', 'succeeded', 1],
  ['rollback', 'preview submit edit approve', 'failed', 0],
  ['rollback', 'first second preview submit approve finish refresh', 'unverified', 1],
  ['rollback', 'second preview submit approve first finish refresh', 'succeeded', 1],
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
test('an unauthorized approval is journaled and never dispatches', () => {
  const state = run('rollback', 'preview submit self');
  assert.equal(state.phase, 'awaiting_approval');
  assert.equal(state.rejection, 'not-an-approver');
  assert.equal(state.run.events.at(-1).state, 'approval_refused');
  assert.equal(state.dispatches, 0);
});
test('declined, cancelled and already spent requests cannot dispatch twice', () => {
  for (const [history, phase, reason, count] of [
    ['preview submit cancel approve', 'cancelled', 'not-an-approver', 0],
    ['preview submit reject approve', 'rejected', 'not-an-approver', 0],
    ['preview submit approve duplicate', 'running', 'token-used', 1],
    ['preview submit approve cancel', 'running', 'run-busy', 1],
  ]) {
    const state = run('rollback', history);
    assert.equal(state.rejection, reason);
    assert.equal(state.phase, phase);
    assert.equal(state.dispatches, count);
  }
});
test('stale approval retains the actual accepted review and failed re-preparation', () => {
  const state = run('rollback', 'preview submit edit approve');
  assert.deepEqual(state.run.events.map(e => e.state), ['previewed','confirmed','awaiting_approval','approved','failed']);
  assert.equal(state.run.approval.approved_by[0], 'user:bob');
  assert.equal(state.dispatches, 0);
});
test('timeouts require a recorded false observation, and never claim a successful effect', () => {
  const state=run('database','preview submit finish first timeout');
  assert.equal(state.phase,'failed');
  assert.equal(state.run.verification.held,false);
  assert.match(state.run.error,/postcondition not met/);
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
          assert.equal(s.phase, delivered && healthy ? 'succeeded' : 'verifying');

        } else {
          assert.notEqual(s.phase, 'succeeded');
        }
      }
      if (s.phase !== 'succeeded') s = advance(rules, examples.rollback, s, 'refresh').state;
      assert.equal(s.phase, 'succeeded');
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
    assert.equal(run('rollback', sequence + ' ' + missing + ' refresh').phase, 'succeeded');
  }
});

test('successful rollback records every transition in order', () => {
  const s=run('rollback','preview submit self approve finish first second refresh');
  assert.deepEqual(s.run.events.map(e=>e.state), ['previewed','confirmed','awaiting_approval','approval_refused',
    'approved','dispatched','running','executor_succeeded','verifying','succeeded']);
  assert.equal(s.dispatches,1);
  assert.equal(s.run.verification.held,true);
});

test('a merged and cancelled proposal is never evidence for the next run', () => {
  const events = 'preview submit finish merge cancel preview submit finish';
  const retry = run('fix', events);
  assert.equal(retry.merged, false);
  assert.equal(retry.phase, 'unverified');
  assert.equal(retry.run.verification.on_base.commit, 'lab-commit-1');
  assert.equal(retry.run.held_before, true);
  assert.equal(retry.dispatches, 2);
  const independent = run('fix', 'preview submit finish manual cancel preview submit finish');
  assert.equal(independent.phase, 'proposed');
  assert.equal(independent.merged, false);
  assert.ok(independent.commands.includes('merge'));
});

test('job completion reads the published snapshot even when the workload has already changed', () => {
  const command = 'preview submit first second finish';
  const waiting = run('database', command);
  assert.equal(waiting.phase, 'verifying');
  assert.equal(waiting.run.verification.held,false);
  const observed = run('database', command + ' refresh');
  assert.equal(observed.phase, 'succeeded');
  assert.notEqual(observed.run.verification.snapshot,waiting.run.verification.snapshot);
});

test('standalone Git proposals keep their reviewed patch, destination and per-run branch', () => {
  for (const [prior, operation] of [
    ['', 'create'], [proposal + ' manual cancel ', 'update'], [proposal + ' merge cancel ', null],
  ]) {
    const s = run('fix', prior + proposal);
    const { effects, outputs, id } = s.run;
    if (operation === null) {
      assert.deepEqual(effects, []);
      assert.equal(outputs.changed, false);
      assert.equal(outputs.at, 'lab-commit-1');
      continue;
    }
    assert.deepEqual(effects.map(e => [e.resource, e.operation]), [
      ['file:SECURITY.md', operation], ['branch:seikika/fix/<run id>', 'propose'],
    ]);
    assert.match(effects[0].diff, /\n\+Contact security@checkout\.example$/);
    assert.equal(effects[1].base, 'origin/main');
    assert.equal(outputs.branch, 'seikika/fix/' + id);
    assert.deepEqual(outputs.files, [{ path: 'SECURITY.md', operation }]);
  }
});

test('restart preserves exactly the durable grants and external receipts at each approval boundary', () => {
  for (const first of ['approve', 'carol']) {
    const second = first === 'approve' ? 'carol' : 'approve';
    const prepare = first === 'approve' ? 'prepare-carol' : 'prepare-bob';
    const step = (state, op) => advance(rules, examples.rollback, state, op).state;
    const preview = step(initial(), { event: 'preview', twoReviewers: true });
    const partial = step(step(preview, 'submit'), first);
    const staged = step(partial, prepare);
    assert.equal(staged.run.state, 'approved');
    assert.equal(staged.dispatches, 0);
    const restarted = step(staged, 'crash');
    assert.deepEqual(restarted.run, partial.run);
    assert.equal(step(restarted, 'duplicate').rejection, 'token-used');
    const active = step(restarted, second);
    assert.equal(active.run.state, 'running');
    const lost = step(active, 'crash');
    assert.deepEqual(lost.run.events.map(e => e.state),
      ['previewed', 'confirmed', 'awaiting_approval', 'approved', 'approved', 'failed']);
    assert.match(lost.run.error, /effect is unknown/);
    assert.equal(lost.dispatches, 1);
    assert.deepEqual(step(lost, 'crash').run, lost.run);
  }
});

test('confirmation retry after a crash reads only target changes actually published', () => {
  const step = (state, event) => advance(rules, examples.rollback, state, event).state;
  const changed = run('rollback', 'preview submit approve first');
  const beforePublication = step(changed, 'crash');
  assert.equal(step(beforePublication, 'duplicate').rejection, 'token-used');
  const published = step(changed, { event: 'crash', snapshot: 'recovered-publication' });
  assert.equal(step(published, 'duplicate').rejection, 'preview-stale');
  assert.equal(published.run.snapshot, changed.run.snapshot);
  assert.equal(published.dispatches, 1);
});

test('a restored run without a negative baseline cannot claim the action worked', () => {
  const state = run('database', 'preview submit finish first second');
  delete state.run.held_before;
  const next = advance(rules, examples.database, state, 'refresh');
  assert.equal(next.state.phase, 'unverified');
  assert.equal(next.state.run.verification.held_before, null);
  assert.match(next.detail, /unknown before dispatch/);
});
