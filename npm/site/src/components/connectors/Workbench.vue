<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue';
import { load } from '../../lib/connectors/engine.mjs';
import { Live, conformance } from '../../lib/connectors/driver.mjs';
import { workerSpawn } from '../../lib/connectors/worker.mjs';
import type { Card, Check } from '../../lib/connectors/data';
import EventLog, { type LogEntry } from './EventLog.vue';
import CodeEditor from '../CodeEditor.vue';
import { rove } from '../../lib/rove';
import '../../styles/federation.css';
import '../../styles/connectors.css';

/** Write a connector in JavaScript and run it against Seikika's real rules (the hub, framing,
 * validation and reconciliation from seikika-connect-core, compiled to WebAssembly). Each process
 * is a Web Worker; crashes, bad output and hangs end it, and Seikika restarts it with backoff. */
const props = defineProps<{ cards: Card[]; runtime: string; wasm: string; kit: Record<string, Check[]> }>();

const key = ref(props.cards[0].key);
const card = computed(() => props.cards.find((c) => c.key === key.value) ?? props.cards[0]);
const code = ref(card.value.code);
const ids = ref(card.value.ids.join(', '));
const timeout = ref(10);
const priority = ref('interactive');
type Tab = 'log' | 'catalog' | 'commands' | 'kit';
const TABS: Tab[] = ['log', 'catalog', 'commands', 'kit'];
const tab = ref<Tab>('log');
function tabKey(e: KeyboardEvent) {
  const k = rove(e, TABS, tab.value);
  if (k) tab.value = k;
}
const wire = ref(true);
const log = ref<LogEntry[]>([]);
const state = shallowRef<any>(null);
const checks = ref<Check[] | null>(null);
const exchanges = ref<{ label: string; sent: string[]; got: any[] }[]>([]);
const busy = ref<'' | 'live' | 'kit'>('');
const error = ref('');
let live: Live | null = null;
let t0 = 0;
let poll: ReturnType<typeof setInterval> | undefined;

function pick(k: string) {
  stop();
  key.value = k;
  code.value = card.value.code;
  ids.value = card.value.ids.join(', ');
  checks.value = null;
  exchanges.value = [];
  log.value = [];
  state.value = null;
  history.replaceState(null, '', `?card=${k}`);
}
// The page is prerendered with the first card; `?card=` is read after hydration so they match.
onMounted(() => {
  const k = new URLSearchParams(location.search).get('card');
  if (k && k !== key.value && props.cards.some((c) => c.key === k)) pick(k);
});

const add = (e: { kind: string; text: string }) => {
  log.value.push({ t: performance.now() - t0, kind: e.kind, text: e.text });
  if (log.value.length > 600) log.value.splice(0, log.value.length - 600);
};

async function start() {
  stop();
  error.value = '';
  log.value = [];
  t0 = performance.now();
  try {
    const engine = await load(props.wasm);
    live = new Live(engine, { spawn: workerSpawn(props.runtime, code.value), connector: card.value.connector, records: card.value.records, onEvent: add });
    live.start();
    busy.value = 'live';
    poll = setInterval(() => { if (live) state.value = live.state(); }, 250);
  } catch (e) {
    error.value = `The engine did not load: ${(e as Error).message}`;
  }
}

function stop() {
  if (kitRun) { kitRun.abort(); kitRun = null; busy.value = ''; }
  clearInterval(poll);
  if (live) { state.value = live.state(); live.stop(); live = null; }
  if (busy.value === 'live') busy.value = '';
}

function send(command: 'refresh' | 'resync') {
  if (!live) return;
  const kind = card.value.records[0];
  const request = command === 'refresh'
    ? { command, kind, external_ids: ids.value.split(',').map((s) => s.trim()).filter(Boolean), priority: priority.value, timeout_ms: timeout.value * 1000 }
    : { command, kinds: card.value.records, priority: priority.value, timeout_ms: timeout.value * 1000 };
  const id = live.enqueue(request);
  add({ kind: 'request', text: `${command} queued as ${id} (${priority.value}, ${timeout.value} s deadline)` });
  tab.value = 'log';
}

let kitRun: AbortController | null = null;

async function runKit() {
  stop();
  const run = (kitRun = new AbortController());
  busy.value = 'kit';
  tab.value = 'kit';
  checks.value = null;
  exchanges.value = [];
  error.value = '';
  try {
    const engine = await load(props.wasm);
    checks.value = await conformance(engine, {
      spawn: workerSpawn(props.runtime, code.value), records: card.value.records, timeoutMs: 15_000,
      onExchange: (label: string, sent: string[], got: any[]) => exchanges.value.push({ label, sent, got }),
      signal: run.signal,
    });
  } catch (e) {
    if (!run.signal.aborted) error.value = `The kit stopped: ${(e as Error).message}`;
  } finally {
    if (kitRun === run) { kitRun = null; busy.value = ''; }
  }
}

const TONES: Record<string, string> = { succeeded: 'ok', partial: 'warning', timed_out: 'warning', cancelled: 'warning', failed: 'error' };
const tone = (status: string) => TONES[status] ?? 'info';
const edited = computed(() => code.value !== card.value.code);
const passed = computed(() => checks.value?.filter((c) => c.passed).length ?? 0);
const commands = computed(() => [...(state.value?.commands ?? [])].reverse());
function tabLabel(t: Tab) {
  if (t === 'log') return 'Timeline';
  if (t === 'catalog') return `Catalog (${state.value?.records?.length ?? 0})`;
  if (t === 'commands') return `Commands (${state.value?.commands?.length ?? 0})`;
  return `Conformance${checks.value ? ` (${passed.value}/${checks.value.length})` : ''}`;
}
onBeforeUnmount(stop);
</script>

<template>
  <div class="cx fed not-content">
    <div class="cx-cards" role="group" aria-label="Test cards">
      <button v-for="c in cards" :key="c.key" type="button" :aria-pressed="c.key === key" @click="pick(c.key)">
        {{ c.title }}<small>{{ c.proves }}</small>
      </button>
    </div>
    <p>{{ card.summary }}</p>
    <div class="cx-split">
      <div>
        <CodeEditor id="cx-code" v-model="code" language="javascript" label="Connector source" height="26rem" />
        <div class="cx-row" style="margin-top: .5rem">
          <button class="primary" type="button" :disabled="busy === 'kit'" @click="start">{{ busy === 'live' ? 'Restart' : 'Run' }}</button>
          <button type="button" :disabled="busy !== 'live'" @click="stop">Stop</button>
          <button type="button" :disabled="busy === 'kit'" @click="runKit">Run conformance</button>
          <button v-if="edited" type="button" @click="code = card.code">Reset code</button>
        </div>
        <p class="fed-muted">
          Tab indents; Escape, then Tab, leaves the editor. The card's globals: <code>connector</code>, <code>upstream</code>, <code>log</code>, <code>crash</code>,
          <code>sleep</code>, <code>rand</code> and <code>SESSION</code> (restarts so far). Handlers get <code>out</code>
          with <code>record</code>, <code>notFound</code>, <code>delete</code>, <code>snapshotComplete</code>,
          <code>state</code>, <code>error</code> and <code>raw</code>.
        </p>
      </div>
      <div class="fed-panel">
        <div class="fed-card" style="margin-bottom: .75rem">
          <div class="cx-row">
            <label class="cx-ids">Ids <input v-model="ids" :disabled="busy !== 'live'" /></label>
            <label>Deadline <input v-model.number="timeout" type="number" min="1" max="120" style="width: 4.5rem" :disabled="busy !== 'live'" /> s</label>
            <label>Priority
              <select v-model="priority" :disabled="busy !== 'live'">
                <option>interactive</option><option>verification</option><option>background</option>
              </select>
            </label>
          </div>
          <div class="cx-row" style="margin-top: .5rem">
            <button type="button" :disabled="busy !== 'live'" @click="send('refresh')">Refresh these ids</button>
            <button type="button" :disabled="busy !== 'live'" @click="send('resync')">Resync {{ card.records.join(', ') }}</button>
            <span class="fed-muted" v-if="busy !== 'live'">Press Run to start the connector.</span>
            <span class="fed-muted" v-else>{{ state?.registration ? `registered as ${state.registration.instance}` : 'waiting for register…' }} · {{ state?.in_flight?.length ?? 0 }} in flight</span>
          </div>
        </div>
        <p v-if="error" class="fed-status" data-s="error">{{ error }}</p>
        <div class="fed-tabs" role="tablist" aria-label="Session views">
          <button v-for="t in TABS" :key="t" type="button" role="tab" :id="`cx-tab-${t}`" aria-controls="cx-panel" :aria-selected="tab === t"
            :tabindex="tab === t ? 0 : -1" @click="tab = t" @keydown="tabKey">{{ tabLabel(t) }}</button>
        </div>
        <div id="cx-panel" role="tabpanel" :aria-labelledby="`cx-tab-${tab}`">
          <div v-if="tab === 'log'">
            <label style="margin-bottom: .4rem"><input v-model="wire" type="checkbox" /> Show wire lines</label>
            <EventLog :entries="log" :wire="wire" />
          </div>
          <table v-else-if="tab === 'catalog'">
            <thead><tr><th>Kind</th><th>External id</th><th>Data</th></tr></thead>
            <tbody>
              <tr v-for="r in state?.records ?? []" :key="r.kind + r.externalId"><td>{{ r.kind }}</td><td><code>{{ r.externalId }}</code></td><td><code>{{ JSON.stringify(r.data) }}</code></td></tr>
              <tr v-if="!state?.records?.length"><td colspan="3" class="fed-muted">The catalog is empty. Run the connector and resync.</td></tr>
            </tbody>
          </table>
          <table v-else-if="tab === 'commands'">
            <thead><tr><th>Id</th><th>Command</th><th>Status</th><th class="num">Deliveries</th><th>Errors</th></tr></thead>
            <tbody>
              <tr v-for="c in commands" :key="c.id">
                <td><code>{{ c.id }}</code></td>
                <td>{{ c.command }} {{ c.kind ?? c.kinds?.join(', ') }}<span v-if="c.joined" class="fed-muted"> (+{{ c.joined }} joined)</span></td>
                <td><span class="fed-status" :data-s="tone(c.status)">{{ c.status }}</span></td>
                <td class="num">{{ c.attempts }}</td>
                <td><code v-for="(e, i) in c.errors" :key="i" style="display: block">{{ e.code }}: {{ e.message }}</code></td>
              </tr>
              <tr v-if="!commands.length"><td colspan="5" class="fed-muted">No commands yet.</td></tr>
            </tbody>
          </table>
          <div v-else>
            <p v-if="!checks && busy !== 'kit'" class="fed-muted">
              The same checks <code>seikika connector test</code> runs, from the same Rust code. Press Run conformance.
              Built with this card unedited, it {{ kit[key]?.every((c) => c.passed) ? 'passes all' : `fails ${kit[key]?.filter((c) => !c.passed).length} of` }} {{ kit[key]?.length }} checks.
            </p>
            <p v-if="busy === 'kit'" class="fed-muted">Running exchange {{ exchanges.length + 1 }}…</p>
            <table v-if="checks">
              <thead><tr><th>Result</th><th>Check</th><th>Detail</th></tr></thead>
              <tbody>
                <tr v-for="c in checks" :key="c.name">
                  <td><span class="fed-status" :data-s="c.passed ? 'pass' : 'fail'">{{ c.passed ? '✓ pass' : '✗ fail' }}</span></td>
                  <td>{{ c.name }}</td><td class="fed-muted">{{ c.detail }}</td>
                </tr>
              </tbody>
            </table>
            <details v-if="exchanges.length" style="margin-top: .75rem">
              <summary>The exchanges ({{ exchanges.length }})</summary>
              <div v-for="(x, i) in exchanges" :key="i" style="margin: .5rem 0">
                <strong>{{ x.label }}</strong>
                <EventLog :entries="[...x.sent.map((s) => ({ t: 0, kind: 'deliver', text: s })), ...x.got.map((m) => ({ t: 0, kind: 'line', text: JSON.stringify(m) }))]" />
              </div>
            </details>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
