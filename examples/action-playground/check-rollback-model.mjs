// Run directly with Node. --report prints every witness and negative-control path.
// --histories emits the shortest native/Chromium replay schedules as JSON.
// --mutant NAME produces its shortest failing history; --replay '["preview",...]'
// executes one path (optionally with --mutant). No server or clock is required.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { performance } from 'node:perf_hooks';
import { advance, examples } from '../../npm/site/public/action-playground/lab.mjs';
import { check, initial, moves, next, publishes, reviewers, stateKey } from './rollback-model.mjs';

const depth = 10;
const actorForCut = event => event.includes('bob') ? reviewers[0] : reviewers[1];

// Non-vacuity requirements for the finite graph and shortest portable test cases.
// These predicates select observable situations; none prescribes a sequence of clicks.
const witnesses = {
  'self-refused': (s, p, e) => e === 'self',
  'repeated-grant': (s, p, e) => e === 'approve' && p.phase === 'pending' && p.grants.includes(reviewers[0]),
  'confirmation-retry': (s, p, e) => e === 'duplicate' && s.phase === 'pending',
  'retry-after-edit': (s, p, e) => e === 'duplicate' && s.selected !== s.reviewed,
  'retry-after-publication': (s, p, e) => e === 'duplicate' && s.selected === s.reviewed
    && s.published.some((value, i) => value !== s.previewFacts[i]),
  'partial-survives': (s, p, e) => e === 'crash' && s.phase === 'pending' && s.grants.length === 1,
  'interrupted-review': (s, p, e) => e.startsWith('cut-'),
  'second-request-review-cut': (s, p, e) => e.startsWith('cut-') && s.attempt === 2 && s.deliveries.length === 1,
  'crash-while-verifying': (s, p, e) => p.phase === 'verifying' && e === 'crash',
  'verified-after-restart': (s, p, e) => s.phase === 'succeeded' && p.unchecked,
  'verified-before-restart': (s, p, e) => e === 'crash' && p.phase === 'succeeded',
  'interrupted-retry': s => s.phase === 'running' && s.recovery === 'interrupted-review',
  'stale-review': s => s.phase === 'stale',
  'unknown-effect': s => s.phase === 'unknown',
  'unknown-effect-retry': (s, p, e) => s.phase === 'unknown' && e === 'duplicate',
  'unknown-grant-retry': (s, p, e) => s.phase === 'unknown' && e === 'approve',
  'repeated-recovery': (s, p, e) => p.phase === 'unknown' && e === 'crash',
  'fresh-request': s => s.deliveries.length === 2 && s.deliveries[0].target !== s.deliveries[1].target,
  'deployment-only': (s, p, e) => e === 'refresh' && s.phase === 'verifying' && s.published[0] === s.reviewed,
  'health-only': (s, p, e) => e === 'refresh' && s.phase === 'verifying' && s.published[1] === s.reviewed,
  'unpublished-world': s => s.phase === 'verifying' && s.deployed === s.reviewed && s.healthy === s.reviewed,
  'old-release': (s, p, e) => e === 'refresh' && s.reviewed === 'v40' && s.published.every(v => v === 'v41'),
  'old-deployment': (s, p, e) => e === 'refresh' && s.reviewed === 'v40' && s.published.join() === 'v41,v40',
  'old-health': (s, p, e) => e === 'refresh' && s.reviewed === 'v40' && s.published.join() === 'v40,v41',
  'held-before': s => s.phase === 'unverified',
  'verified': s => s.phase === 'succeeded',
};

const mutations = {
  'admit-duplicate': { when: witnesses['confirmation-retry'], change: o => { o.rejection = null; } },
  'wrong-spent-code': { when: witnesses['confirmation-retry'], change: o => { o.rejection = 'preview-stale'; } },
  'wrong-stale-code': { when: witnesses['retry-after-publication'], change: o => { o.rejection = 'token-used'; } },
  'rewrite-input': { when: (s, p, e) => e === 'edit' && s.phase === 'pending',
    change: o => { o.run.inputs.release = 'v40'; } },
  'rewrite-effect': { when: (s, p, e) => e === 'edit' && s.phase === 'pending',
    change: o => { o.run.effects[0].target = 'v40'; } },
  'new-id-after-restart': { when: witnesses['partial-survives'], change: o => { o.run.id += '-new'; } },
  'count-reviewer-twice': { when: witnesses['repeated-grant'],
    change: o => { o.run.approval.approved_by.push(reviewers[0]); } },
  'substitute-requester': { when: witnesses['self-refused'],
    change: o => { o.run.approval.approved_by.push('user:ann'); } },
  'weaken-review-policy': { when: s => s.phase === 'pending', change: o => { o.run.approval.approvers.pop(); } },
  'dispatch-before-quorum': { when: s => s.phase === 'pending' && s.grants.length === 1,
    change: o => { o.dispatches++; } },
  'forget-ack': { when: witnesses['partial-survives'], change: o => { o.run.approval.approved_by = []; } },
  'keep-inflight-grant': { when: witnesses['interrupted-review'],
    change: o => { o.run.approval.approved_by = [...reviewers]; } },
  'dispatch-stale-plan': { when: witnesses['stale-review'], change: o => { o.dispatches++; } },
  'journal-dispatch-before-grants': { when: s => s.phase === 'running',
    change: o => { o.run.events.unshift({ state: 'dispatched' }); } },
  'recover-as-success': { when: witnesses['unknown-effect'], change: o => { o.run.state = 'succeeded'; } },
  'redispatch-on-retry': { when: witnesses['unknown-effect-retry'], change: o => { o.dispatches++; } },
  'accept-health-alone': { when: witnesses['health-only'], change: o => { o.run.state = 'succeeded'; } },
  'accept-deployment-alone': { when: witnesses['deployment-only'], change: o => { o.run.state = 'succeeded'; } },
  'lose-returned-job': { when: witnesses['crash-while-verifying'], change: o => { o.run.state = 'failed'; } },
  'use-unpublished-facts': { when: witnesses['unpublished-world'], change: o => { o.run.state = 'succeeded'; } },
  'accept-old-release': { when: witnesses['old-release'], change: o => { o.run.state = 'succeeded'; } },
  'accept-old-deployment': { when: witnesses['old-deployment'], change: o => { o.run.state = 'succeeded'; } },
  'accept-old-health': { when: witnesses['old-health'], change: o => { o.run.state = 'succeeded'; } },
  'credit-held-before': { when: witnesses['held-before'], change: o => { o.run.state = 'succeeded'; } },
  'cite-wrong-condition': { when: witnesses.verified, change: o => { o.run.verification.postcondition = 'true'; } },
  'cite-old-publication': { when: witnesses.verified, change: o => { o.run.verification.snapshot = o.run.snapshot; } },
};

async function loadWasm() {
  const asset = new URL('../../npm/site/public/action-playground/rules.wasm', import.meta.url);
  return (await WebAssembly.instantiate(readFileSync(asset))).instance.exports;
}

function step(rules, previous, event, snapshot, ack) {
  const apply = (s, e, extra = {}) => advance(rules, examples.rollback, s, {
    event: e, ...(publishes(e) ? { snapshot } : {}), ...extra,
  }).state;
  if (event.startsWith('cut-')) {
    const partial = apply(previous, ack === reviewers[0] ? 'approve' : 'carol');
    assert.deepEqual(partial.run.approval.approved_by, [ack], 'partial grant acknowledged');
    const preparing = apply(partial, ack === reviewers[0] ? 'prepare-carol' : 'prepare-bob');
    assert.deepEqual(preparing.workerCheckpoint, partial.run, 'preparation retains the last acknowledged grant');
    assert.equal(preparing.dispatches, partial.dispatches, 'preparation does not deliver a job');
    return apply(preparing, 'crash');
  }
  return apply(previous, event, event === 'preview' ? { twoReviewers: true } : {});
}

function leanHistories(rules) {
  const cases = JSON.parse(readFileSync(new URL('./lean.json', import.meta.url), 'utf8'));
  assert.equal(cases.length, 16);
  for (const [events, phase] of cases) {
    let model = initial();
    let observed = {};
    const ids = [];
    for (const [index, event] of events.entries()) {
      assert.ok(moves(model).includes(event), JSON.stringify(events));
      const snapshot = 'publication-' + (index + 1);
      const expected = next(model, event, snapshot);
      observed = step(rules, observed, event, snapshot);
      check(expected, model, event, observed, ids);
      model = expected;
    }
    assert.equal(model.phase, phase, JSON.stringify(events));
  }
}

export async function explore({ modelOnly = false, mutant = null, replay = null } = {}) {
  if (replay !== null) assert.ok(Array.isArray(replay) && replay.length > 0 && replay.length <= depth,
    'replay requires 1 to ' + depth + ' events');
  if (mutant) assert.ok(Object.hasOwn(mutations, mutant), 'unknown mutant ' + mutant);
  const rules = modelOnly ? null : await loadWasm();
  if (rules && !replay && !mutant) leanHistories(rules);
  const first = initial();
  const queue = [{ model: first, history: [], actual: {}, ids: [] }];
  const seen = new Set([stateKey(first)]);
  const covered = new Map();
  const killed = new Map();
  let edges = 0;
  for (let i = 0; i < queue.length; i++) {
    const { model, history, actual, ids } = queue[i];
    if (history.length >= (replay?.length ?? depth)) continue;
    const events = replay ? [replay[history.length]] : moves(model);
    for (const event of events) {
      assert.ok(!replay || moves(model).includes(event), 'event outside exploration alphabet at ' + JSON.stringify(history));
      const path = [...history, event];
      const snapshot = 'publication-' + path.length;
      const ack = event.startsWith('cut-') ? actorForCut(event) : null;
      const expected = next(model, event, snapshot, ack);
      const hostIds = [...ids];
      let observed = null;
      try {
        if (rules) {
          observed = step(rules, actual, event, snapshot, ack);
          const pristineIds = [...hostIds];
          check(expected, model, event, observed, hostIds);
          for (const [name, defect] of Object.entries(mutations)) {
            if ((mutant && name !== mutant) || killed.has(name) || !defect.when(expected, model, event)) continue;
            // A shared defect produces this same corrupt observation on both hosts.
            // The independent spec judges it without comparing host outputs.
            const broken = structuredClone(observed);
            defect.change(broken);
            const test = () => check(expected, model, event, broken, [...pristineIds]);
            if (mutant) test();
            assert.throws(test, assert.AssertionError, 'surviving mutant ' + name);
            killed.set(name, path);
          }
        }
      } catch (error) {
        throw new Error((mutant ?? 'conformance') + ' at ' + JSON.stringify(path) + ': ' + error.message, { cause: error });
      }
      for (const [name, hit] of Object.entries(witnesses)) {
        if (!covered.has(name) && hit(expected, model, event)) covered.set(name, path);
      }
      edges++;
      const key = stateKey(expected);
      if (replay || !seen.has(key)) {
        seen.add(key);
        queue.push({ model: expected, actual: observed, history: path, ids: hostIds });
      }
    }
    // Breadth-first nodes hold full WASM journals. Release visited representatives.
    queue[i] = null;
  }
  if (!replay) {
    assert.deepEqual([...covered.keys()].sort(), Object.keys(witnesses).sort(), 'all required situations reached');
    if (rules) assert.deepEqual([...killed.keys()].sort(), Object.keys(mutations).sort(), 'all corruptions detected');
  }
  return { depth, states: seen.size, edges, covered: Object.fromEntries(covered), killed: Object.fromEntries(killed) };
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const args = process.argv.slice(2);
  const start = performance.now();
  const value = key => args.includes(key) ? args[args.indexOf(key) + 1] : null;
  const replay = args.includes('--replay') ? JSON.parse(value('--replay')) : null;
  if (args.includes('--replay')) assert.ok(Array.isArray(replay), 'replay requires an event array');
  const report = await explore({ modelOnly: args.includes('--histories'), mutant: value('--mutant'),
    replay });
  if (args.includes('--histories')) {
    const schedules = replay ? { replay } : report.covered;
    console.log(JSON.stringify(Object.entries(schedules).map(([name, events]) =>
      ({ name: 'model-' + name, example: 'rollback', model: true, events }))));
  } else if (args.includes('--report')) {
    console.log(JSON.stringify(report, null, 2));
  } else {
    const elapsed = ((performance.now() - start) / 1000).toFixed(2);
    const prefix = replay ? 'Replay depth ' + replay.length : 'Rollback model depth ' + report.depth;
    console.log(prefix + ', ' + report.states + ' states, ' + report.edges + ' edges, '
      + Object.keys(report.covered).length + ' witnesses, ' + Object.keys(report.killed).length
      + ' controls detected in ' + elapsed + 's.');
  }
}
