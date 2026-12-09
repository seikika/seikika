/* global document, Option */
import { advance, commands, examples, initial } from './lab.mjs';

const byId = id => document.getElementById(id);
const names = { preview: 'Preview as requester', submit: 'Submit request', wait: 'Advance 10 min 1 sec',
  approve: 'Approve as Bob', edit: 'Change proposed effect', finish: 'Finish executor job',
  merge: 'Merge proposed commit', manual: 'Fix main independently', refresh: 'Refresh evidence' };
const phases = { ready: 'Ready to preview', preview: 'Preview issued', expired: 'Confirmation expired',
  approval: 'Awaiting approval', stale: 'Approval stale', dispatched: 'Dispatched', proposed: 'Proposed',
  verifying: 'Verifying', verified: 'Succeeded · verified', unverified: 'Unverified' };
const select = byId('example');
for (const [id, ex] of Object.entries(examples)) select.add(new Option(ex.title, id));
let rules, state;
function render() {
  const ex = examples[select.value];
  byId('title').textContent = ex.title;
  byId('intent').textContent = ex.intent;
  const values = [['Target', ex.target], ['Current effect', ex.change(state.revision)], ['Run', phases[state.phase]],
    ...(ex.git ? [
      ['Finding', state.seen ? 'Cleared on last refresh' : 'Open on last refresh'],
      ['Change evidence', state.merged ? 'Proposal merged into main' : (state.independent && state.seen ? 'Independent fix observed · proposal still unmerged' : 'No merged proposal observed')],
    ] : ex.parts.map((part, i) => [part, (i ? state.second : state.first) === state.revision ? 'Yes at target' : 'No at target'])),
    ['Executor', state.executor + ' · dispatches ' + state.dispatches], ['Last observation', ex.fact + (state.seen ? ' · yes' : ' · no') + ' (effect revision ' + state.seenRevision + ')'],
    ['Clock', state.now + ' seconds'], ['Effect revision', String(state.revision)]];
  byId('facts').replaceChildren(...values.flatMap(([label, value]) => {
    const term = document.createElement('dt'), definition = document.createElement('dd');
    term.textContent = label; definition.textContent = value; return [term, definition];
  }));
  byId('events').replaceChildren(...commands(state, ex).map(event => {
    const button = document.createElement('button'); button.textContent = event === 'first' ? ex.operations[0] : event === 'second' ? ex.operations[1] : names[event];
    button.onclick = () => { const next = advance(rules, ex, state, event); state = next.state;
      const row = document.createElement('li'); row.textContent = next.detail;
      byId('log').append(row);
      if (byId('log').children.length > 40) byId('log').firstElementChild.remove();
      render();
      (byId('events').querySelector('button') ?? byId('reset')).focus({preventScroll: true}); };
    return button;
  }));
}
function reset() {
  state = initial(); byId('log').replaceChildren(); render();
}
try {
  const response = await fetch(new URL('./rules.wasm', import.meta.url));
  if (!response.ok) throw new Error('load failed');
  rules = (await WebAssembly.instantiate(await response.arrayBuffer())).instance.exports;
  select.onchange = reset; byId('reset').onclick = reset; reset();
} catch {
  byId('events').textContent = 'Could not load the decision engine. Reload to try again.';
  byId('reset').disabled = true;
}
