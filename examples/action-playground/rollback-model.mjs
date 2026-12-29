// A specification for the payments fixture, expressed in terms of requests, people,
// external jobs and observations. No service, simulator or journal code is imported.
import assert from 'node:assert/strict';

export const reviewers = ['user:bob', 'user:carol'];
export const initial = () => ({
  phase: 'idle', selected: 'v41', deployed: 'v42', healthy: 'v42',
  published: ['v42', 'v42'], publication: null, reviewed: null, previewSnapshot: null, previewFacts: null,
  heldBefore: false, grants: [], attempt: 0, deliveries: [], evidence: null, unchecked: false, recovery: null,
});

const terminal = phase => ['succeeded', 'unverified', 'stale', 'unknown'].includes(phase);
const matches = (facts, release) => facts.every(fact => fact === release);
export const publishes = event => ['preview', 'refresh', 'crash'].includes(event) || event.startsWith('cut-');

// A finite environment. At most two requests, one edit, two named reviewers, and two
// independently changing external facts. Repetitions are edges, including no-op retries.
export function moves(s) {
  const events = [];
  if (s.phase === 'idle' || terminal(s.phase) && s.attempt < 2) events.push('preview');
  if (s.phase === 'previewed') events.push('submit');
  if (['idle', 'running', 'verifying'].includes(s.phase)) {
    if (s.deployed !== s.selected) events.push('first');
    if (s.healthy !== s.selected) events.push('second');
  }
  if (s.selected === 'v41' && ['idle', 'pending', 'unknown', 'stale'].includes(s.phase)) events.push('edit');
  if (s.phase === 'pending') {
    events.push('self', 'approve', 'carol');
    if (!s.grants.length && s.reviewed === s.selected) events.push('cut-bob-first', 'cut-carol-first');
  }
  if (s.phase === 'running') events.push('finish');
  if (s.phase === 'verifying') events.push('refresh');
  if (s.phase === 'unknown') events.push('approve', 'carol');
  if (s.attempt && s.phase !== 'previewed') events.push('duplicate', 'crash');
  return events;
}

function observe(s) {
  s.unchecked = false;
  if (matches(s.published, s.reviewed)) {
    s.phase = s.heldBefore ? 'unverified' : 'succeeded';
    s.evidence = s.publication;
  } else s.phase = 'verifying';
}

function grant(s, actor) {
  if (s.phase !== 'pending' || !reviewers.includes(actor) || s.grants.includes(actor)) return;
  s.grants = [...s.grants, actor].sort();
  if (s.grants.length === reviewers.length) {
    if (s.selected !== s.reviewed) s.phase = 'stale';
    else {
      s.phase = 'running';
      s.deliveries = [...s.deliveries, { attempt: s.attempt, target: s.reviewed }];
    }
  }
}

// "first" and "second" alter independent workload probes. Only a publication makes
// them observable to verification. A crash during a job loses its outcome forever.
// Once the job has returned, a crash loses only the observations, and the next one decides.
export function next(previous, event, snapshot, acknowledgedActor) {
  const s = { ...previous };
  if (publishes(event)) {
    s.published = [s.deployed, s.healthy];
    s.publication = snapshot;
  }
  if (event === 'preview') {
    Object.assign(s, { reviewed: s.selected, phase: 'previewed', previewSnapshot: snapshot, previewFacts: s.published,
      heldBefore: matches(s.published, s.selected), grants: [], recovery: null, evidence: null, unchecked: false });
  } else if (event === 'submit') {
    s.attempt++;
    s.phase = 'pending';
  } else if (event === 'edit') s.selected = 'v40';
  else if (event === 'first') s.deployed = s.selected;
  else if (event === 'second') s.healthy = s.selected;
  else if (event === 'approve' || event === 'carol') grant(s, event === 'approve' ? reviewers[0] : reviewers[1]);
  else if (event.startsWith('race-')) {
    for (const actor of reviewers) grant(s, actor);
  } else if (event.startsWith('cut-')) {
    // One response returned before the injected kill. The peer was still blocked in
    // planning, before the durable final grant or a delivery. Its response was lost.
    assert.ok(reviewers.includes(acknowledgedActor), 'cut requires a witnessed acknowledgment');
    grant(s, acknowledgedActor);
    s.recovery = 'interrupted-review';
  } else if (event === 'crash') {
    if (s.phase === 'running') s.phase = 'unknown';
    if (s.phase === 'verifying') s.unchecked = true;
    s.recovery = 'restart';
  } else if (event === 'finish' || event === 'refresh') {
    if (['running', 'verifying'].includes(s.phase)) observe(s);
  } else assert.ok(['self', 'duplicate'].includes(event), 'unknown event ' + event);
  return s;
}

// Snapshot handles and run IDs are host-local. The model keeps their concrete values
// while checking a representative; renaming handles cannot change the enabled moves.
export function stateKey(s) {
  const { publication, previewSnapshot, evidence, ...key } = s;
  return JSON.stringify({ ...key, samePublication: publication === previewSnapshot,
    currentEvidence: evidence != null && evidence === publication });
}

export function check(s, previous, event, actual, ids, native = false) {
  const { run, rejection, dispatches } = actual;
  assert.equal(dispatches, s.deliveries.length, 'one delivery per authorized request');
  if (event === 'duplicate') {
    const changed = s.selected !== s.reviewed || s.published.some((value, i) => s.previewFacts[i] !== value);
    assert.equal(rejection, changed ? 'preview-stale' : 'token-used', 'retry distinguishes changed bindings from spent token');
  }
  if (event === 'self' || ['approve', 'carol'].includes(event)) {
    const actor = event === 'approve' ? reviewers[0] : event === 'carol' ? reviewers[1] : 'user:ann';
    const eligible = previous.phase === 'pending' && reviewers.includes(actor) && !previous.grants.includes(actor);
    assert.equal(rejection ?? null, eligible ? null : 'not-an-approver', 'review response agrees with eligibility');
  }
  if (['idle', 'previewed'].includes(s.phase)) {
    assert.ok(!run, 'preview does not admit a run');
    return;
  }
  assert.ok(run?.id, 'admitted request must be readable');
  if (event === 'submit') {
    assert.ok(!ids.includes(run.id), 'new confirmation must allocate a fresh run');
    ids[s.attempt] = run.id;
  }
  assert.equal(run.id, ids[s.attempt], 'stable request identity across retries and restarts');
  assert.equal(run.action, 'rollback');
  assert.equal(run.executor, 'command');
  assert.equal(run.entity, 'service:payments');
  assert.equal(run.requested_by, 'user:ann');
  assert.deepEqual(run.inputs, { release: s.reviewed }, 'immutable requested release');
  assert.deepEqual(run.effects, [{ resource: 'payments', target: s.reviewed }], 'immutable reviewed effects');
  assert.equal(run.snapshot, s.previewSnapshot, 'immutable admission publication');
  assert.equal(Boolean(run.held_before), s.heldBefore, 'held at admission');
  assert.equal(run.approval?.required, true);
  assert.deepEqual([...run.approval.approvers].sort(), reviewers, 'exact reviewer policy');
  assert.deepEqual([...run.approval.approved_by].sort(), s.grants, 'only acknowledged grants survive');
  assert.deepEqual(run.approval.satisfied.map(({ approver, by }) => [approver, by]).sort(),
    s.grants.map(actor => [actor, actor]), 'one eligible principal per grant');
  if (actual.receipts) {
    assert.deepEqual(actual.receipts, s.deliveries.map(({ attempt, target }) => ({
      run: ids[attempt], effect: { resource: 'payments', target },
    })), 'workload received the authorized arguments for the original run');
  }
  const recorded = [];
  for (const entry of run.events) {
    if (entry.state === 'approved') recorded.push(entry.by);
    if (entry.state === 'dispatched') assert.deepEqual([...recorded].sort(), reviewers, 'dispatch journal follows quorum');
  }
  assert.deepEqual(recorded.sort(), s.grants, 'journal records exactly the durable grants');
  // Native command workers buffer their journal under a lease until the command returns.
  if (native && s.phase === 'running' && run.state === 'approved') return;
  const expected = { pending: 'awaiting_approval', stale: 'failed', unknown: 'failed' }[s.phase] ?? s.phase;
  assert.equal(run.state, expected, 'request outcome');
  if (s.phase === 'unknown') assert.match(run.error, /effect is unknown/, 'unresolved external effect');
  if (s.phase === 'stale') assert.match(run.error, /preview.stale/, 'changed plan invalidates final approval');
  // They also keep their observations to themselves until one of them decides the outcome.
  if (s.phase === 'verifying' && (s.unchecked || native && !run.verification)) {
    assert.ok(!run.verification, 'a restart keeps no observation');
    return;
  }
  if (['verifying', 'unverified', 'succeeded'].includes(s.phase)) {
    assert.equal(run.verification?.held, s.phase !== 'verifying', 'published deployment AND health match');
    assert.equal(run.verification.postcondition, 'entity.release == inputs.release && entity.healthy == inputs.release',
      'verification identifies the reviewed condition');
    assert.equal(run.verification.snapshot, s.evidence ?? s.publication, 'publication supporting the decision');
    if (s.phase !== 'verifying') {
      assert.equal(run.verification.held_before, s.heldBefore, 'attribution uses the pre-action observation');
    }
  }
}

// Project either native REST observations or Chromium state onto the same public
// contract. Acknowledgments come from each host's caller responses, independently
// of the recovered run. Only actor order is inferred from those observations.
export function checkTrace(trace, browserStates = null) {
  const ids = [];
  let model = initial();
  for (const [index, cp] of trace.checkpoints.entries()) {
    const state = browserStates?.[index];
    const calls = state ? Object.entries(state.calls ?? {}).map(([actor, c]) =>
      ({ actor, lost: c.transport, saved: c.saved, refused: c.rejection }))
      : cp.concurrent.map(c => ({ actor: c.actor, lost: c.transport, saved: c.response, refused: c.response?.code }));
    const { event, publication } = cp;
    let ack;
    try {
      if (event.startsWith('cut-')) {
        const returned = calls.filter(call => !call.lost);
        const lost = calls.filter(call => call.lost === 'connection-lost');
        assert.equal(returned.length, 1, 'one caller received a grant');
        assert.equal(lost.length, 1, 'one caller lost its response');
        ack = 'user:' + returned[0].actor;
        assert.deepEqual(returned[0].saved.approval.approved_by, [ack], 'response acknowledges its own durable grant');
        assert.notEqual(returned[0].actor, lost[0].actor, 'two distinct reviewers');
      }
      for (const call of calls.filter(c => !c.lost && !c.refused)) {
        assert.ok(call.saved.approval.approved_by.includes('user:' + call.actor), 'successful response names its caller');
      }
      const expected = next(model, event, publication.snapshot, ack);
      const actual = state ?? { run: cp.run, receipts: cp.receipts, dispatches: cp.receipts.length, rejection: cp.rejection };
      if (event === 'preview' && !state) {
        assert.deepEqual(cp.previewEffects, [{ resource: 'payments', target: expected.reviewed }], 'reviewed workload plan');
      }
      assert.deepEqual(publication.facts, { release: expected.published[0], healthy: expected.published[1] },
        'publication matches the external schedule');
      check(expected, model, event, actual, ids, !state);
      model = expected;
    } catch (error) {
      const history = trace.checkpoints.slice(0, index + 1).map(c => c.event);
      throw new Error(trace.name + ' ' + (state ? 'Chromium' : 'native') + ' ' + JSON.stringify(history)
        + ': ' + error.message, { cause: error });
    }
  }
}
