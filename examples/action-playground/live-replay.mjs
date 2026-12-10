// The oracle is a JSON trace produced by live-replay.py's HTTP requests and workload receipts.
import assert from 'node:assert/strict';
import { stdin } from 'node:process';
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

function compare(caseData, states) {
  const ids = new Map();
  const dispatchIds = [];
  let previousDispatches = 0;
  let gitPreview;
  const pushed = [];
  for (const [index, checkpoint] of caseData.checkpoints.entries()) {
    const { event, publication, receipts, run, rejection, world } = checkpoint;
    try {
      const s = states[index];
      if (checkpoint.http !== null) {
        assert.equal(checkpoint.http >= 400, Boolean(s.rejection), 'HTTP accepted or rejected the event');
      }
      assert.equal(s.rejection, rejection, 'API problem code');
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
      // The service holds a lease while the command is executing and polling. Before it saves
      // its journal, compare the visible prefix AND correlate all additional browser events
      // with the immutable journal that the same server run eventually persisted.
      assert.deepEqual(simulated.slice(0, visible.length), visible, 'visible native journal');
      assert.deepEqual(simulated, complete.slice(0, simulated.length), 'event order against final native journal');
      const buffered = ['approved', 'confirmed'].includes(run.state) && receipts.some(r => r.run === run.id);
      if (!buffered || index === caseData.checkpoints.length - 1) {
        assert.deepEqual(simulated, visible, 'complete journal');
        assert.equal(s.run.state, run.state, 'run state');
        assert.equal(s.run.error, run.error, 'error detail');
        checkEvidence(s.run.verification, run.verification);
      } else {
        if (!caseData.checkpoints.slice(0, index + 1).some(cp =>
          cp.run?.id === run.id && ['finish', 'fail'].includes(cp.event))) {
          assert.equal(s.run.state, 'running', 'the external job is blocked in the workload');
        }
        if (s.run.state === 'verifying') {
          const evidence = s.run.verification;
          assert.equal(evidence.snapshot, publication.snapshot, 'buffered observation publication');
          assert.equal(evidence.postcondition, finalRun.verification.postcondition, 'buffered observation condition');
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
  console.log(`PASS ${caseData.name}: ${caseData.events.join(' → ')}`);
}

let data = '';
for await (const chunk of stdin) data += chunk;
const cases = JSON.parse(data);
const browser = await launchChromium();
try {
  const page = await browser.newPage();
  await page.goto(process.argv[2]);
  for (const c of cases) {
    const inputs = c.checkpoints.map(({ event, publication, world, previewEffects, run }) => {
      const input = { event };
      if (['preview', 'finish', 'refresh'].includes(event)) input.snapshot = publication.snapshot;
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
      let state = initial();
      return inputs.map(input => {
        state = advance(instance.exports, examples[id], state, input).state;
        return state;
      });
    }, { id: c.example, inputs });
    compare(c, states);
  }
} finally {
  await browser.close();
}
console.log(`Compared ${cases.length} native/Chromium histories, ${cases.reduce((n, c) => n + c.events.length, 0)} checkpoints.`);
