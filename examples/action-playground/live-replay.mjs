// The oracle is a JSON trace produced by live-replay.py's HTTP requests and workload receipts.
import assert from 'node:assert/strict';
import { stdin } from 'node:process';
import { checkTrace } from './rollback-model.mjs';
import { launchChromium } from '../../npm/report-ui/scripts/chromium.mjs';

// Compare every event in order, with all actors and notes. The clocks have different origins.
// Only the host-specific timestamp is omitted after checking its presence, syntax and order.
function journal(run) {
  let previous = -Infinity;
  return run.events.map(({ at, ...event }) => {
    const instant = Date.parse(at);
    assert.ok(/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/.test(at) && Number.isFinite(instant) && instant >= previous,
      `invalid or decreasing event timestamp ${at}`);
    previous = instant;
    // Each host allocates its own run ID. A refusal must still cite this run.
    if (event.note?.includes(run.id)) event.note = event.note.replaceAll(run.id, '<this run>');
    return event;
  });
}

function checkEvidence(actual, expected) {
  // after_secs is wall-clock polling latency. Both hosts must record elapsed time on the same
  // observations and both must use the exact publication that supports the decision.
  for (const verification of [actual, expected]) {
    if (verification && 'after_secs' in verification) assert.ok(Number.isInteger(verification.after_secs) && verification.after_secs >= 0);
  }
  const normalized = v => v && { ...v, ...('after_secs' in v ? { after_secs: 'measured' } : {}) };
  assert.deepEqual(normalized(actual), normalized(expected));
}

function checkGitDelivery(s, checkpoint, preview) {
  const { run, world, receipts } = checkpoint;
  const { effects, baseCommit, baseMatches } = preview;
  assert.deepEqual(run.effects, effects, 'native confirmation retained the preview');
  assert.deepEqual(s.run.effects, effects, 'browser confirmation retained the reviewed file and branch');
  assert.deepEqual(receipts.filter(r => r.run === run.id).map(r => r.effect), [{ resource: 'checkout' }],
    'one checkout job belongs to this request');
  const proposal = world.proposals.find(p => p.run === run.id);
  if (checkpoint.event === 'fail') {
    assert.equal(proposal, undefined, 'failed job pushed no branch');
    assert.deepEqual(s.run.outputs, run.outputs);
    return;
  }
  if (baseMatches) {
    assert.deepEqual(effects, [], 'unchanged worktree had no proposed effects');
    assert.equal(proposal, undefined, 'unchanged worktree pushed no branch');
    assert.equal(world.baseCommit, baseCommit, 'unchanged job left main at its reviewed commit');
    for (const result of [s.run, run]) {
      assert.deepEqual(result.outputs, { changed: false, base: 'origin/main', at: baseCommit });
    }
    return;
  }

  assert.ok(proposal, 'the Git remote received a commit owned by this run');
  assert.equal(proposal.requester, run.requested_by, 'the commit identifies the requester');
  assert.equal(proposal.parent, baseCommit, 'the commit descends directly from the reviewed base');
  assert.equal(proposal.files.length, 1, 'only the policy file was changed');
  const [file] = proposal.files;
  assert.equal(file.path, 'SECURITY.md');
  assert.equal(file.content, 'Contact security@checkout.example\n', 'complete policy bytes in the pushed tree');
  const operation = { A: 'create', M: 'update' }[file.status];
  assert.ok(operation, 'file was created or updated');
  const branch = 'seikika/fix/<run id>';
  assert.deepEqual(effects, [
    { resource: 'file:' + file.path, operation, diff: file.patch },
    { resource: 'branch:' + branch, operation: 'propose', base: 'origin/main' },
  ], 'the full reviewed patch and destination match independently read Git objects');
  assert.equal(proposal.branch, branch.replace('<run id>', run.id), 'remote branch belongs to this receipt');
  for (const result of [s.run, run]) {
    assert.equal(result.outputs.branch, branch.replace('<run id>', result.id));
    assert.equal(result.outputs.base, 'origin/main');
    assert.equal(result.outputs.commit, proposal.commit);
    assert.equal(result.outputs.pushed, true);
    assert.deepEqual(result.outputs.files, [{ path: file.path, operation }]);
  }
}

// The simulation has no remote, so the address that the native preview names is checked here.
function withoutRepository(effects) {
  if (!Array.isArray(effects)) return;
  for (const effect of effects.filter(e => e.operation === 'propose')) {
    assert.ok(effect.repository, 'the preview names the repository');
    assert.equal(effect.description, `one commit in ${effect.repository}`);
    delete effect.repository;
    delete effect.description;
  }
}

function compare(caseData, states) {
  const ids = new Map();
  const dispatchIds = [];
  let previousDispatches = 0;
  let gitPreview;
  const pushed = [];
  for (const [index, checkpoint] of caseData.checkpoints.entries()) {
    const { event, publication, receipts, run, rejection, world, concurrent } = checkpoint;
    try {
      const s = states[index];
      if (checkpoint.http !== null) {
        assert.equal(checkpoint.http >= 400, Boolean(s.rejection), 'HTTP accepted or rejected the event');
      }
      if (concurrent?.length) {
        const first = concurrent.map(call => call.retries[0]?.interval ?? call.interval);
        assert.ok(first[0][0] < first[1][1] && first[1][0] < first[0][1], 'initial approval requests overlap');
        const [earlier, later] = s.order.map(actor => concurrent.find(call => call.actor === actor));
        assert.ok(earlier.interval[0] <= later.interval[1], 'serialization respects completed-before-started calls');
        for (const { actor, http, response, transport, retries } of concurrent) {
          const result = s.calls[actor];
          const peer = concurrent.find(call => call.actor !== actor);
          for (const retry of retries) {
            assert.equal(retry.http, 409);
            assert.equal(retry.code, result.contention, 'browser rejected a held review lease');
            assert.ok(retry.interval[0] <= peer.interval[1] && peer.interval[0] <= retry.interval[1],
              'transient lease conflict overlaps the competing approval request');
          }
          assert.equal(result.transport, transport, actor + ' approval transport');
          if (transport) continue;
          const expectedStatus = { 'not-an-approver': 403, 'run-busy': 409 }[result.rejection] ?? 200;
          assert.equal(http, expectedStatus, actor + ' approval HTTP status');
          assert.equal(result.rejection, response.code ?? null, actor + ' approval problem code');
          if (http === 200) {
            assert.deepEqual(result.saved.approval, response.approval, actor + ' approval receipt');
            assert.equal(result.saved.state, response.state);
            assert.deepEqual(journal(result.saved), journal(response));
          }
        }
      } else assert.equal(s.rejection, rejection, 'API problem code');
      if (s.dispatches > previousDispatches) dispatchIds.push(s.run.id);
      previousDispatches = s.dispatches;
      assert.equal(s.dispatches, receipts.length, 'observed external job count');
      assert.equal(Boolean(s.run), Boolean(run), 'admitted run');
      if (caseData.example === 'fix') {
        if (event === 'preview') {
          gitPreview = { effects: checkpoint.previewEffects, baseCommit: world.baseCommit, baseMatches: world.baseMatches };
        }
        if (event === 'finish' || event === 'fail') {
          checkGitDelivery(s, checkpoint, gitPreview);
          if (event === 'finish' && !gitPreview.baseMatches) pushed.push(run.id);
        }
        assert.deepEqual(world.proposals.map(p => p.run).sort(), [...pushed].sort(),
          'every remote proposal has exactly one completed, change-producing job');
        assert.equal(s.merged, world.proposalOnMain, 'proposal commit ancestry on main');
        assert.equal(s.live, world.hasPolicy, 'actual file on main');
      } else if (caseData.example === 'database') {
        assert.equal(s.first === s.revision, world.databaseExists, 'database creation');
        assert.equal(s.second === s.revision, world.bound, 'checkout read through binding');
      } else {
        assert.equal(s.first === s.revision, world.release === world.requestedRelease, 'deployed release');
        assert.equal(s.second === s.revision, world.healthy === world.requestedRelease, 'healthy release');
      }
      if (!run) continue;
      const finalRun = caseData.runs[run.id];
      const complete = journal(finalRun);
      if (!ids.has(run.id)) {
        assert.ok(!Array.from(ids.values()).includes(s.run.id), 'two native runs share a simulator ID');
        ids.set(run.id, s.run.id);
      }
      assert.equal(s.run.id, ids.get(run.id), 'run identity remains stable');
      assert.deepEqual(dispatchIds, receipts.map(r => ids.get(r.run)), 'each executor receipt belongs to its run');
      for (const key of ['action', 'entity', 'executor', 'inputs', 'requested_by', 'snapshot', 'approval']) {
        assert.deepEqual(s.run[key], run[key], key);
      }
      assert.deepEqual(s.run.effects, run.effects, 'effects approved for this native run');
      if (caseData.example !== 'fix') {
        for (const receipt of receipts.filter(r => r.run === run.id)) {
          assert.deepEqual([receipt.effect], s.run.effects, 'actual command arguments delivered to the workload');
        }
      }
      assert.equal(Boolean(s.run.held_before), Boolean(run.held_before), 'held at admission');
      const visible = journal(run);
      const simulated = journal(s.run);
      if (event === 'timeout') {
        for (const result of [s.run, run]) {
          const failureAt = Date.parse(result.events.at(-1).at) / 1000;
          assert.ok(Number.isFinite(result.deadline) && failureAt >= result.deadline,
            'verification failed before its recorded deadline');
        }
      }
      // The service holds a lease while the command is executing and polling. It saves its journal
      // when the command returns, and its observations with the outcome. Before that, compare the
      // visible prefix AND correlate all additional browser events with the immutable journal that
      // the same server run eventually persisted.
      assert.deepEqual(simulated.slice(0, visible.length), visible, 'visible native journal');
      const buffered = ['approved', 'confirmed', 'verifying'].includes(run.state) && receipts.some(r => r.run === run.id);
      const interrupted = buffered && finalRun.error?.includes('its effect is unknown')
        && caseData.checkpoints.slice(index + 1).some(cp => cp.event === 'crash' && cp.run?.id === run.id);
      const unfinished = caseData.model && buffered && ['approved', 'verifying'].includes(finalRun.state);
      const returned = caseData.checkpoints.slice(0, index + 1).some(cp =>
        cp.run?.id === run.id && cp.event === 'finish');
      if (unfinished || interrupted) {
        assert.deepEqual(journal(s.workerCheckpoint), visible, 'durable journal before terminal save');
        const volatile = returned ? [] : ['dispatched', 'running'];
        assert.deepEqual(simulated.slice(visible.length).map(e => e.state), volatile,
          'volatile journal matches the receipt and observed workload return');
      } else {
        assert.deepEqual(simulated, complete.slice(0, simulated.length), 'event order against final native journal');
      }
      if (!buffered || index === caseData.checkpoints.length - 1 && !unfinished) {
        assert.deepEqual(simulated, visible, 'complete journal');
        assert.equal(s.run.state, run.state, 'run state');
        const localError = r => r.error?.replaceAll(r.id, '<this run>');
        assert.equal(localError(s.run), localError(run), 'error detail');
        checkEvidence(s.run.verification, run.verification);
      } else {
        if (!caseData.checkpoints.slice(0, index + 1).some(cp =>
          cp.run?.id === run.id && ['finish', 'fail'].includes(cp.event))) {
          assert.equal(s.run.state, 'running', 'the external job is blocked in the workload');
        }
        if (s.run.state === 'verifying') {
          const evidence = s.run.verification;
          if (evidence) assert.equal(evidence.snapshot, publication.snapshot, 'buffered observation publication');
          if (evidence && finalRun.verification) assert.equal(evidence.postcondition, finalRun.verification.postcondition, 'buffered observation condition');
        }
      }

      if (event === 'refresh' || event === 'finish' && caseData.example !== 'fix') {
        const facts = publication.facts;
        // The external observations supply the identity of the target and independent samples.
        // No execution outcome returned by the WASM is used to construct these inputs.
        const holds = caseData.example === 'fix' ? facts.hasPolicy
          : caseData.example === 'database' ? facts.bound
          : facts.release === publication.requestedRelease && facts.healthy === publication.requestedRelease;
        assert.equal(s.run.entity, publication.entity, 'observed target');
        assert.equal(s.seen, holds, 'observed target fact');
        if (s.run.verification) assert.equal(s.run.verification.held, holds, 'verification held');
      }
    } catch (error) {
      throw new Error(`${caseData.name}, event ${index + 1} (${event}): ${error.message}`, { cause: error });
    }
  }

}

// Demonstrate the failure mode of a purely differential test using *observed* outputs.
// Both hosts credit the same pre-existing healthy release. Parity must still pass,
// while each host independently fails its attribution obligation.
function checkSharedAttributionDefect(c, baseline) {
  const native = structuredClone(c);
  const chromium = structuredClone(baseline);
  const nativeRun = native.checkpoints.at(-1).run;
  for (const run of [nativeRun, native.runs[nativeRun.id], chromium.at(-1).run]) {
    assert.equal(run.state, 'unverified');
    run.state = 'succeeded';
    run.events.at(-1).state = 'succeeded';
  }
  compare(native, chromium);
  assert.throws(() => checkTrace(native), /request outcome/);
  assert.throws(() => checkTrace(native, chromium), /request outcome/);
}

let data = '';
for await (const chunk of stdin) data += chunk;
const cases = JSON.parse(data);
for (const { checkpoints } of cases) {
  for (const { previewEffects, run } of checkpoints) {
    [previewEffects, run?.effects].forEach(withoutRepository);
  }
}
const browser = await launchChromium();
try {
  const page = await browser.newPage();
  await page.goto(process.argv[2]);
  for (const c of cases) {
    if (c.boundary || c.model) checkTrace(c);
    const inputs = c.checkpoints.map(({ event, publication, world, previewEffects, run }) => {
      const input = { event };
      if (event === 'preview' && (c.boundary || c.model)) input.twoReviewers = true;
      if (['preview', 'finish', 'refresh', 'crash'].includes(event) || event.startsWith('cut-')) input.snapshot = publication.snapshot;
      if (event === 'preview' && c.example === 'fix') {
        input.gitPatch = previewEffects.find(effect => effect.resource === 'file:SECURITY.md')?.diff;
      }
      if (event === 'finish' && c.example === 'fix') {
        input.proposalCommit = world.proposals.find(p => p.run === run.id)?.commit;
        Object.assign(input, { base: world.base, baseCommit: world.baseCommit, baseMatches: world.baseMatches });
      }
      return input;
    });
    const states = await page.evaluate(async ({ id, inputs }) => {
      const { advance, examples, initial } = await import('./lab.mjs');
      const { instance } = await WebAssembly.instantiateStreaming(fetch('./rules.wasm'));
      // HTTP calls overlap. Try both serial orders independently of server responses.
      let paths = [[]];
      const step = (state, input) => advance(instance.exports, examples[id], state, input).state;
      for (const input of inputs) {
        paths = paths.flatMap(path => {
          const before = path.at(-1) ?? initial();
          const cut = input.event.startsWith('cut-');
          if (!cut && !input.event.startsWith('race-')) return [[...path, step(before, input)]];
          return [['bob', 'carol'], ['carol', 'bob']].map(order => {
            let state = before;
            const calls = {};
            for (const actor of order) {
              const review = actor === 'bob' ? 'approve' : 'carol';
              const busy = step(state, { event: review, reviewLeaseHeld: true });
              if (JSON.stringify(busy.run) !== JSON.stringify(state.run) || busy.dispatches !== state.dispatches) {
                throw new Error('lease contention changed the run');
              }
              if (cut && actor === order[1]) {
                const preparing = step(state, { event: 'prepare-' + actor });
                if (preparing.run.state !== 'approved' || preparing.dispatches !== state.dispatches) {
                  throw new Error('final approval must be in preparation when interrupted');
                }
                state = step(preparing, { event: 'crash', snapshot: input.snapshot });
                calls[actor] = { transport: 'connection-lost', contention: busy.rejection };
                continue;
              }
              state = step(state, { event: review });
              calls[actor] = { rejection: state.rejection, contention: busy.rejection, saved: state.workerCheckpoint ?? state.run };
            }
            return [...path, { ...state, calls, order }];
          });
        });
      }
      return paths;
    }, { id: c.example, inputs });
    // A single ordering must explain every response AND the remainder of this history.
    const errors = [];
    const matched = states.some(path => {
      try {
        if (c.boundary || c.model) checkTrace(c, path);
        compare(c, path);
        if (c.name === 'model-held-before') checkSharedAttributionDefect(c, path);
        return true;
      }
      catch (err) { errors.push(err.message); return false; }
    });
    assert.ok(matched, [...new Set(errors)].join('\n'));
    console.log(`PASS ${c.name}: ${c.events.join(' → ')}`);
  }
} finally {
  await browser.close();
}
console.log(`Compared ${cases.length} native/Chromium histories, ${cases.reduce((n, c) => n + c.events.length, 0)} checkpoints.`);
