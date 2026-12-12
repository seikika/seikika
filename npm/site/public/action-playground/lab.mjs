export const examples = {
  fix: {
    id: 'fix', title: 'Fix a missing security policy',
    target: 'checkout / main',
    intent: 'An agent proposes adding SECURITY.md to checkout. Bob reviews the proposed commit on its branch. Find out when the run can take credit for clearing the finding.',
    change: revision => revision === 1 ? 'Add SECURITY.md with security@checkout.example' : 'Add SECURITY.md with incident-desk-' + revision + '@checkout.example',
    fact: 'SECURITY.md on main',
    git: true,
  },
  database: {
    id: 'database', title: 'Provision a development database', target: 'checkout / development',
    intent: 'Request the approved development Postgres class. The executor accepts the request, but the workload needs a working binding before it can use the database.',
    change: revision => 'Bind checkout to development Postgres, class ' + (revision === 1 ? 'small' : 'medium'),
    fact: 'Workload can query its database',
    parts: ['Database exists', 'Workload bound'], operations: ['Create database', 'Bind workload'],
  },
  rollback: {
    id: 'rollback', title: 'Roll back an unhealthy release', target: 'payments / production',
    intent: 'Ask Bob to review a rollback. Observe both the requested release and a passing health check before declaring the service recovered.',
    change: revision => 'Restore release v' + (revision === 1 ? '41' : '40') + ' and verify health',
    fact: 'Requested release serving healthy traffic',
    operations: ['Record deployment report', 'Record passing health sample'],
  },
};

// The page sends the simulated host inputs and renders the Run returned by the Rust module.
const encode = new TextEncoder();
const decode = new TextDecoder();
export function initial() { return {}; }

export function advance(rules, example, state, event) {
  const op = typeof event === 'string' ? {event} : event;
  const input = encode.encode(JSON.stringify({example:example.id,state,...op}));
  const ptr = rules.input(input.length);
  new Uint8Array(rules.memory.buffer, ptr, input.length).set(input);
  const packed = rules.step();
  const bytes = new Uint8Array(rules.memory.buffer, Number(packed >> 32n), Number(packed & 0xffffffffn));
  const next = JSON.parse(decode.decode(bytes));
  return {state: next, detail: describe(example, state, next, op.event)};
}

function describe(ex, before, next, event) {
  if (next.rejection) {
    const reason = next.run?.events.at(-1);
    return [next.rejection, reason?.state === 'approval_refused' && reason.note].filter(Boolean).join(' · ');
  }
  if (next.run?.state === 'failed') return next.run.error;
  switch (event) {
    case 'preview': return 'Preview captured the intended effect and current target evidence.';
    case 'submit': return next.phase === 'awaiting_approval' ? 'Request submitted for independent review.' : 'The executor received the request.';
    case 'wait': return 'Advanced the simulated clock by 10 minutes and 1 second.';
    case 'edit': return 'Effect changed from “' + ex.change(before.revision) + '” to “' + ex.change(next.revision) + '”.';
    case 'approve': return 'Bob approved the current effect.';
    case 'reject': return 'Bob rejected the request.';
    case 'cancel': return 'The requester cancelled the run.';
    case 'finish':
      if (next.run.verification?.on_base) return 'The base already contained the requested change. The executor created no proposal.';
      return ex.git ? 'The executor opened a proposal. Its commit is still off main.' : 'The executor returned. The verifier checked the latest published snapshot.';
    case 'manual': return 'Another maintainer fixed main independently. The proposal is still unmerged.';
    case 'merge': return 'Bob reviewed and merged the proposed commit into main.';
    case 'first': case 'second':
      if (ex.id === 'rollback') {
        const report = event === 'first' ? 'Deployment reported ' + next.targetFacts.release : 'Health check passed for ' + next.targetFacts.healthy;
        return report + '. Refresh evidence to publish the reports for verification.';
      }
      return ex.parts[event === 'first' ? 0 : 1] + '. Refresh to observe the target.';
    case 'refresh':
      if (ex.git && next.phase === 'proposed' && next.seen) return 'Finding cleared by an independent change. This proposal has no merge evidence.';
      if (next.run.verification?.held) {
        const before = next.run.verification.held_before;
        if (before === true) return 'The condition already held before dispatch.';
        if (before === false && next.run.state === 'succeeded') return 'Fresh evidence confirms the requested change.';
        return 'The condition holds now, but it was unknown before dispatch. The effect remains unverified.';
      }
      return 'Waiting for evidence of the requested change.';
    default: return event;
  }
}
