// The clock, executor and observed target are independent simulated inputs. Rust decides
// token age, approval validity, merge evidence and what a refreshed postcondition proves.
export const examples = {
  fix: {
    title: 'Fix a missing security policy',
    target: 'checkout / main',
    intent: 'An agent proposes adding SECURITY.md to checkout. Bob reviews the change. Find out when the run can take credit for clearing the finding.',
    change: revision => revision === 1 ? 'Add SECURITY.md with security@checkout.example' : 'Add SECURITY.md with incident-desk-' + revision + '@checkout.example',
    fact: 'SECURITY.md on main',
    git: true, review: true,
  },
  database: {
    title: 'Provision a development database', target: 'checkout / development',
    intent: 'Request the approved development Postgres class. The executor accepts the request, but the workload needs a working binding before it can use the database.',
    change: revision => 'Bind checkout to development Postgres, class ' + (revision === 1 ? 'small' : 'medium'),
    fact: 'Workload can query its database', review: false,
    parts: ['Database exists', 'Workload bound'], operations: ['Create database', 'Bind workload'],
  },
  rollback: {
    title: 'Roll back an unhealthy release', target: 'payments / production',
    intent: 'Ask Bob to review a rollback. Observe both the requested release and a passing health check before declaring the service recovered.',
    change: revision => 'Restore release v' + (revision === 1 ? '41' : '40') + ' and verify health',
    fact: 'Requested release serving healthy traffic', review: true,
    parts: ['Requested release deployed', 'Requested release healthy'], operations: ['Deploy requested release', 'Set health check passing'],
  },
};

export function initial() {
  return { phase: 'ready', now: 0, issued: 0, revision: 1, reviewed: 0,
    first: 0, second: 0, seenRevision: 1, before: false, live: false, seen: false, merged: false, independent: false, dispatches: 0, executor: 'Idle' };
}

export function commands(s, example) {
  const available = [];
  if (['ready', 'expired', 'stale'].includes(s.phase)) available.push('preview');
  if (s.phase === 'preview') available.push('submit', 'wait');
  if (s.phase === 'approval') {
    available.push('approve');
    if (s.revision === 1) available.push('edit');
  }
  if (s.phase === 'dispatched') available.push('finish');
  if (s.phase === 'proposed' && !s.merged) {
    available.push('merge');
    if (!s.independent) available.push('manual');
  }
  if (!example.git && ['ready', 'dispatched', 'verifying'].includes(s.phase)) {
    if (s.first !== s.revision) available.push('first');
    if (s.second !== s.revision && (example !== examples.database || s.first === s.revision)) available.push('second');
  }
  if (['proposed', 'verifying'].includes(s.phase)) available.push('refresh');
  return available;
}

export function targetHolds(s, example) {
  return example.git ? s.live : s.first === s.revision && s.second === s.revision;
}

export function advance(rules, example, state, event) {
  if (!commands(state, example).includes(event)) throw new Error('Event unavailable in this state');
  const s = { ...state };
  let detail;
  switch (event) {
    case 'preview':
      s.phase = 'preview'; s.issued = s.now; s.reviewed = s.revision; s.before = targetHolds(s, example); s.seen = s.before; s.seenRevision = s.revision;
      detail = 'Preview captured the intended effect and the current target fact.'; break;
    case 'wait':
      s.now += 601; detail = 'Advanced the simulated clock by 10 minutes and 1 second.'; break;
    case 'submit':
      if (!rules.token_valid(s.issued, s.now)) {
        s.phase = 'expired'; detail = 'Confirmation expired. Preview again. No work dispatched.';
      } else if (example.review) {
        s.phase = 'approval'; detail = 'Request submitted for independent human review.';
      } else {
        s.phase = 'dispatched'; s.dispatches++; s.executor = 'Running';
        detail = 'Development policy admitted the request. The executor received it.';
      }
      break;
    case 'edit':
      s.revision++; detail = 'Effect changed from “' + example.change(s.revision - 1) + '” to “' + example.change(s.revision) + '”.'; break;
    case 'approve':
      if (rules.approval_current(s.reviewed, s.revision)) {
        s.phase = 'dispatched'; s.dispatches++; s.executor = 'Running';
        detail = 'Bob approved the current effect. The executor received the request.';
      } else {
        s.phase = 'stale'; detail = 'Approval refused because the effect changed. Preview again.';
      }
      break;
    case 'finish':
      s.executor = 'Finished'; s.phase = example.git ? 'proposed' : 'verifying';
      detail = example.git ? 'The executor opened a proposal. Its commit is still off main.' : 'The executor finished. Refresh the target to verify the requested result.'; break;
    case 'manual':
      s.live = true; s.independent = true; detail = 'Another maintainer fixed main independently. The proposal is still unmerged.'; break;
    case 'merge':
      s.live = true; s.merged = true; detail = 'The proposed commit landed on main. Refresh to observe it.'; break;
    case 'first':
    case 'second':
      s[event] = s.revision;
      detail = example.parts[event === 'first' ? 0 : 1] + '. The catalog will see this on refresh.';
      break;
    case 'refresh': {
      s.seen = targetHolds(s, example); s.seenRevision = s.revision;
      if (example.git && !rules.can_check_change(s.merged)) {
        detail = s.seen ? 'Finding cleared by an independent change. This proposal has no merge evidence.' : 'Main still lacks the policy. This proposal is waiting for merge.';
        break;
      }
      const result = rules.observed(s.before, s.seen);
      s.phase = ['verifying', 'unverified', 'verified'][result];
      detail = ['Waiting for a fresh positive observation.', 'The target already satisfied the condition before this run.', 'Fresh evidence confirms the requested change.'][result];
      break;
    }
  }
  return { state: s, detail };
}
