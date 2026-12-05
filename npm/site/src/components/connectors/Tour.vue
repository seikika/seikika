<script setup lang="ts">
import { reactive } from 'vue';
import { load } from '../../lib/connectors/engine.mjs';
import { Live, conformance } from '../../lib/connectors/driver.mjs';
import { workerSpawn } from '../../lib/connectors/worker.mjs';
import type { Card, Chapter } from '../../lib/connectors/data';
import EventLog, { type LogEntry } from './EventLog.vue';
import '../../styles/federation.css';
import '../../styles/connectors.css';

/** The protocol's rules, one at a time. Each chapter was played at build time and its claims
 * checked; "Play it here" replays it in your browser with the same engine and a real Worker. */
const props = defineProps<{ chapters: Chapter[]; cards: Card[]; runtime: string; wasm: string; base: string }>();
const runs = reactive<Record<string, { busy: boolean; log: LogEntry[]; verdict?: Record<string, any>; error?: string }>>({});

function claims(ch: Chapter, v: Record<string, any> | undefined) {
  const out: { text: string; ok: boolean | null }[] = [];
  for (const [k, want] of Object.entries(ch.expect)) {
    if (k === 'events') {
      for (const [e, n] of Object.entries(want as Record<string, number>)) out.push({ text: `${n} × ${e.replace('_', ' ')}`, ok: v ? (v.events?.[e] ?? 0) === n : null });
    } else {
      const label = { statuses: 'command ends', records: 'records in the catalog', failed: 'checks fail', invariants_held: 'invariants hold' }[k] ?? k;
      out.push({ text: `${label}: ${Array.isArray(want) ? want.join(', ') : want}`, ok: v ? JSON.stringify(v[k]) === JSON.stringify(want) : null });
    }
  }
  return out;
}

async function play(ch: Chapter) {
  runs[ch.key] = { busy: true, log: [] };
  const r = runs[ch.key];
  const t0 = performance.now();
  const add = (e: { kind: string; text: string }) => r.log.push({ t: performance.now() - t0, kind: e.kind, text: e.text });
  try {
    const engine = await load(props.wasm);
    if (ch.sim) {
      const profile = engine.call('profiles').find((p: any) => p.key === ch.sim!.profile).profile;
      const rep = engine.call('sim.run', { profile, seed: ch.sim.seed });
      for (const n of rep.seikika.notes.slice(0, 40)) r.log.push({ t: n.t, kind: n.kind, text: n.text });
      r.verdict = { invariants_held: rep.invariants.filter((i: any) => i.seikika_holds).length };
      return;
    }
    const card = props.cards.find((c) => c.key === ch.card)!;
    const code = ch.append ? `${card.code}\n${ch.append}\n` : card.code;
    const base = ch.session ?? 0;
    const spawnAt = workerSpawn(props.runtime, code);
    const spawn = (o: any) => spawnAt({ ...o, session: base + o.session });
    if (ch.kit) {
      const results = await conformance(engine, { spawn, records: card.records, timeoutMs: 15_000,
        onExchange: (label: string, _s: string[], got: any[]) => add({ kind: 'exchange', text: `${label}: ${got.length} messages` }) });
      for (const c of results.filter((c: any) => !c.passed)) add({ kind: 'fail', text: `${c.name}${c.detail ? ` (${c.detail})` : ''}` });
      r.verdict = { failed: results.filter((c: any) => !c.passed).length };
      return;
    }
    const live = new Live(engine, { spawn, connector: card.connector, records: card.records, onEvent: add });
    live.start();
    const ids: string[] = [];
    for (const step of ch.steps ?? []) {
      ids.push(live.enqueue(step));
      await live.settle(60_000);
    }
    if (ch.settle_ms) await new Promise((res) => setTimeout(res, ch.settle_ms));
    const state = await live.settle(1000);
    live.stop();
    const events: Record<string, number> = {};
    for (const e of r.log) events[e.kind] = (events[e.kind] ?? 0) + 1;
    r.verdict = { statuses: ids.map((id) => state.commands.find((c: any) => c.id === id)?.status), records: state.records.length, events };
  } catch (e) {
    r.error = (e as Error).message;
  } finally {
    r.busy = false;
  }
}
</script>

<template>
  <ol class="cx cx-steps fed not-content">
    <li v-for="ch in chapters" :key="ch.key" class="fed-card" :id="ch.key">
      <h3>{{ ch.title }}</h3>
      <p><template v-for="(part, i) in ch.lesson.split('`')" :key="i"><code v-if="i % 2">{{ part }}</code><template v-else>{{ part }}</template></template></p>
      <p class="fed-muted" v-if="ch.card">
        Card: <a :href="`${base}/connectors/sandbox/?card=${ch.card}`">{{ cards.find((c) => c.key === ch.card)?.title }}</a><span v-if="ch.session">, from process run {{ ch.session + 1 }}</span><span v-if="ch.append">, with <code>{{ ch.append }}</code></span>
      </p>
      <p class="fed-muted" v-else-if="ch.sim">
        Profile: <a :href="`${base}/connectors/sandbox/fault-lab/?profile=${ch.sim.profile}`">{{ ch.sim.profile }}</a>, seed {{ ch.sim.seed }}
      </p>
      <div class="cx-verdict" aria-label="What this chapter claims">
        <span v-for="c in claims(ch, runs[ch.key]?.verdict ?? ch.verdict)" :key="c.text">
          <span class="fed-status" :data-s="c.ok ? 'pass' : 'fail'">{{ c.ok ? '✓' : '✗' }}</span> {{ c.text }}
        </span>
      </div>
      <div class="cx-row">
        <button type="button" :disabled="runs[ch.key]?.busy" @click="play(ch)">{{ runs[ch.key]?.busy ? 'Playing…' : runs[ch.key] ? 'Play it again' : 'Play it here' }}</button>
        <span class="fed-muted">{{ runs[ch.key]?.verdict ? 'Checked in your browser just now.' : 'Checked when this page was built.' }}</span>
      </div>
      <p v-if="runs[ch.key]?.error" class="fed-status" data-s="error">{{ runs[ch.key].error }}</p>
      <EventLog v-if="runs[ch.key]?.log.length" :entries="runs[ch.key].log" :wire="false" style="margin-top: .6rem; max-height: 18rem" />
    </li>
  </ol>
</template>
