/* global document, Option */
import { advance, examples, initial } from './lab.mjs';

const byId = id => document.getElementById(id);
const names = {
  preview: 'Preview as requester', submit: 'Submit request', wait: 'Advance 10 min 1 sec',
  approve: 'Approve as Bob', self: 'Try requester approval', reject: 'Reject as Bob',
  cancel: 'Cancel as requester', timeout: 'Advance past verification deadline',
  edit: 'Change proposed effect', finish: 'Finish executor job', merge: 'Merge proposed commit',
  manual: 'Fix main independently', refresh: 'Refresh evidence',
};
const phases = {
  ready: 'Ready to preview', previewed: 'Preview issued', expired: 'Confirmation expired',
  awaiting_approval: 'Awaiting approval', running: 'Running', proposed: 'Proposed', failed: 'Failed',
  cancelled: 'Cancelled', rejected: 'Rejected', verifying: 'Verifying', succeeded: 'Succeeded · verified',
  unverified: 'Unverified',
};
const select = byId('example');
for (const [id, example] of Object.entries(examples)) select.add(new Option(example.title, id));
let rules, state, attempt;

function journal(run) {
  return run?.events.map(event => event.state + (event.by ? ' (' + event.by + ')' : '')).join(' → ') || 'No run admitted';
}

function field(label, value) {
  const term = document.createElement('dt'), definition = document.createElement('dd');
  term.textContent = label;
  definition.textContent = value;
  return [term, definition];
}

function render() {
  const example = examples[select.value];
  byId('title').textContent = example.title;
  byId('intent').textContent = example.intent;
  const facts = [['Target', example.target], ['Current effect', example.change(state.revision)]];
  if (state.run && state.reviewed !== state.revision) facts.push(['Submitted effect', example.change(state.reviewed)]);
  facts.push(['Run', phases[state.phase]]);
  if (example.git) {
    facts.push(['Finding', state.seen ? 'Cleared on last refresh' : 'Open on last refresh']);
    const change = state.merged ? 'Proposal merged into main' :
      state.independent && state.seen ? 'Independent fix observed · proposal still unmerged' :
      state.run?.verification?.on_base ? 'Base already contained the requested change' : 'No merged proposal observed';
    facts.push(['Change evidence', change]);
  } else if (example.id === 'rollback') {
    const read = state.lastVerifierRead;
    facts.push(['Latest deployment report', state.targetFacts.release],
      ['Latest passing health sample', state.targetFacts.healthy],
      ['Last verifier read', read
        ? 'Snapshot ' + read.snapshot + ' at ' + read.at + 's simulated · deployed ' + read.facts.release + ' · passing health ' + read.facts.healthy
        : 'No verifier read yet']);
  } else {
    example.parts.forEach((part, i) => facts.push([part, (i ? state.second : state.first) === state.revision ? 'Yes at target' : 'No at target']));
  }
  if (example.id !== 'rollback') facts.push(['Last observation', example.fact + (state.seen ? ' · yes' : ' · no') + ' (effect revision ' + state.seenRevision + ')']);
  facts.push(['Executor dispatches across attempts', String(state.dispatches)], ['Clock', state.now + ' seconds'], ['Effect revision', String(state.revision)]);
  byId('facts').replaceChildren(...facts.flatMap(([label, value]) => field(label, value)));
  byId('journal').textContent = attempt ? 'Attempt ' + attempt + ' · ' + journal(state.run) : '';
  byId('events').replaceChildren(...state.commands.map(event => {
    const button = document.createElement('button');
    if (event === 'first' || event === 'second') {
      const operation = example.operations[event === 'first' ? 0 : 1];
      button.textContent = example.id === 'rollback' ? operation + ' for ' + state.requestedRelease : operation;
    } else button.textContent = names[event];
    button.onclick = () => act(example, event);
    return button;
  }));
}

function act(example, event) {
  if (event === 'preview') {
    if (attempt) {
      const entry = document.createElement('p');
      entry.textContent = 'Attempt ' + attempt + ' · ' + journal(state.run);
      byId('previous').append(entry);
    }
    attempt++;
  }
  const next = advance(rules, example, state, event);
  state = next.state;
  const row = document.createElement('li');
  row.textContent = (attempt ? 'Attempt ' + attempt + ' · ' : '') + next.detail;
  byId('log').append(row);
  render();
  (byId('events').querySelector('button') ?? byId('reset')).focus({preventScroll: true});
}

function reset() {
  attempt = 0;
  state = advance(rules, examples[select.value], initial(), 'reset').state;
  byId('previous').replaceChildren();
  byId('log').replaceChildren();
  render();
}

try {
  const response = await fetch(new URL('./rules.wasm', import.meta.url));
  if (!response.ok) throw new Error('load failed');
  rules = (await WebAssembly.instantiate(await response.arrayBuffer())).instance.exports;
  select.onchange = reset;
  byId('reset').onclick = reset;
  reset();
} catch {
  byId('events').textContent = 'Could not load the action engine. Reload to try again.';
  byId('reset').disabled = true;
}
