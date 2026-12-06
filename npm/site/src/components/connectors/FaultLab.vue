<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from 'vue';
import { load } from '../../lib/connectors/engine.mjs';
import type { Profile } from '../../lib/connectors/data';
import FreshnessChart from './FreshnessChart.vue';
import '../../styles/federation.css';
import '../../styles/connectors.css';

/** Minutes of a portal and one connector against a faulty upstream, in virtual time: Seikika's
 * rules and a hand-rolled sync face the same faults from the same seed. The same simulation runs
 * in `cargo test`, which pins its replay hashes. */
const props = defineProps<{ profiles: Profile[]; wasm: string }>();
const KNOBS: { key: string; label: string; min: number; max: number; step: number; unit: string }[] = [
  { key: 'latency', label: 'Median upstream latency', min: 5, max: 1000, step: 5, unit: 'ms' },
  { key: 'tail', label: 'p99 latency, × median', min: 1, max: 20, step: 0.5, unit: '×' },
  { key: 'error', label: 'Upstream calls that fail (503)', min: 0, max: 60, step: 1, unit: '%' },
  { key: 'stall', label: 'Upstream calls that hang 60 s', min: 0, max: 10, step: 0.1, unit: '%' },
  { key: 'crash', label: 'Full reads that crash the connector', min: 0, max: 50, step: 1, unit: '%' },
  { key: 'empty', label: 'Full reads that get an empty page', min: 0, max: 80, step: 1, unit: '%' },
  { key: 'malformed', label: 'Records with a malformed id', min: 0, max: 20, step: 0.1, unit: '%' },
  { key: 'rate', label: 'Interactive requests per second', min: 0.1, max: 10, step: 0.1, unit: '/s' },
  { key: 'herd', label: 'Identical requests per refresh', min: 1, max: 20, step: 1, unit: '' },
  { key: 'minutes', label: 'Virtual minutes', min: 2, max: 30, step: 1, unit: 'min' },
];
const preset = ref('bad');
const profile = ref<Record<string, number>>({ ...(props.profiles.find((p) => p.key === preset.value) ?? props.profiles[0]).profile });
const seed = ref(1);
const report = shallowRef<any>(null);
const running = ref(false);
const ms = ref(0);
const error = ref('');

function choose(k: string) {
  preset.value = k;
  profile.value = { ...props.profiles.find((p) => p.key === k)!.profile };
  run();
}

async function run() {
  running.value = true;
  error.value = '';
  await new Promise((r) => setTimeout(r, 20));
  try {
    const engine = await load(props.wasm);
    const t = performance.now();
    report.value = engine.call('sim.run', { profile: profile.value, seed: seed.value });
    ms.value = Math.round(performance.now() - t);
  } catch (e) {
    error.value = `The simulation stopped: ${(e as Error).message}`;
  } finally {
    running.value = false;
  }
}
// The page is prerendered with `bad`; `?profile=` is read after hydration so they match.
onMounted(() => {
  const k = new URLSearchParams(location.search).get('profile');
  if (k && props.profiles.some((p) => p.key === k)) choose(k);
  else run();
});

const s = computed(() => report.value?.seikika);
const h = computed(() => report.value?.hand_rolled);
const pct = (v: number) => `${Math.round(v * 100)}%`;
const p50 = (xs: number[]) => (xs.length ? [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)] : 0);
const p99 = (xs: number[]) => (xs.length ? [...xs].sort((a, b) => a - b)[Math.min(xs.length - 1, Math.floor(xs.length * 0.99))] : 0);
const rows = computed(() => s.value && h.value ? [
  ['Mean freshness', pct(s.value.mean_fresh), pct(h.value.mean_fresh)],
  ['Lowest freshness after the first read', pct(s.value.min_fresh), pct(h.value.min_fresh)],
  ['Collapses (a fall of 40 points or more)', s.value.collapses, h.value.collapses],
  ['Malformed ids in the catalog', s.value.garbage, h.value.garbage],
  ['Records missing at the end', s.value.missing_at_end, h.value.missing_at_end],
  ['Requests unanswered after 15 s', s.value.waited, h.value.waited],
  ['Requests never finished', s.value.unfinished, h.value.unfinished],
  ['Request latency, median / p99', `${p50(s.value.latencies)} / ${p99(s.value.latencies)} ms`, `${p50(h.value.latencies)} / ${p99(h.value.latencies)} ms`],
  ['Requests / commands sent', `${s.value.requests} / ${s.value.commands}`, `${h.value.requests} / ${h.value.commands}`],
  ['Upstream calls', s.value.upstream_calls, h.value.upstream_calls],
  ['Connector restarts', s.value.restarts.length, h.value.restarts.length],
  ['Most commands in flight (declared)', `${s.value.max_in_flight} (${s.value.declared_concurrency})`, `${h.value.max_in_flight} (${h.value.declared_concurrency})`],
  ['Deletes held / messages quarantined', `${s.value.held} / ${s.value.quarantined}`, `${h.value.held} / ${h.value.quarantined}`],
  ['Redelivered / gave up', `${s.value.redelivered} / ${s.value.gave_up}`, `${h.value.redelivered} / ${h.value.gave_up}`],
] : []);
const notes = computed(() => (s.value?.notes ?? []).slice(0, 120));
</script>

<template>
  <div class="cx fed not-content">
    <div class="cx-cards" role="group" aria-label="Fault profiles">
      <button v-for="p in profiles" :key="p.key" type="button" :aria-pressed="p.key === preset" @click="choose(p.key)">{{ p.title }}</button>
    </div>
    <div class="cx-split" style="margin-top: .75rem">
      <div class="fed-card">
        <h4>Faults</h4>
        <div v-for="k in KNOBS" :key="k.key" style="margin: .35rem 0">
          <label style="display: grid; grid-template-columns: 1fr 4.5rem; gap: .5rem">
            <span>{{ k.label }}</span><span style="text-align: right; font-variant-numeric: tabular-nums">{{ profile[k.key] }} {{ k.unit }}</span>
          </label>
          <input v-model.number="profile[k.key]" type="range" :min="k.min" :max="k.max" :step="k.step" :aria-label="k.label" style="width: 100%; padding: 0" @change="run" />
        </div>
        <div class="cx-row" style="margin-top: .6rem">
          <label>Seed <input v-model.number="seed" type="number" min="1" style="width: 5rem" @change="run" /></label>
          <button class="primary" type="button" :disabled="running" @click="run">{{ running ? 'Running…' : 'Run' }}</button>
          <button type="button" :disabled="running" @click="seed++; run()">Next seed</button>
        </div>
        <p class="fed-muted" v-if="report">
          {{ profile.minutes }} virtual minutes in {{ ms }} ms. Replay hash <code>{{ s.hash }}</code>: the same seed and faults
          give the same hash natively and here.
        </p>
      </div>
      <div class="fed-panel">
        <p v-if="error" class="fed-status" data-s="error">{{ error }}</p>
        <template v-if="report">
          <FreshnessChart :seikika="s.fresh" :hand="h.fresh" />
          <h4 style="margin-top: 1rem">Invariants</h4>
          <table>
            <thead><tr><th>Invariant</th><th>Seikika</th><th>Hand-rolled</th></tr></thead>
            <tbody>
              <tr v-for="i in report.invariants" :key="i.name">
                <td><strong>{{ i.name }}</strong><div class="fed-muted">{{ i.why }}</div></td>
                <td><span class="fed-status" :data-s="i.seikika_holds ? 'pass' : 'fail'">{{ i.seikika_holds ? '✓' : '✗' }}</span> {{ i.seikika }}</td>
                <td>{{ i.hand_rolled }}</td>
              </tr>
            </tbody>
          </table>
        </template>
      </div>
    </div>
    <template v-if="report">
      <h4 style="margin-top: 1.25rem">Both arms, side by side</h4>
      <table>
        <thead><tr><th>Measure</th><th class="num"><span class="cx-swatch" style="--c: var(--cx-seikika)" />Seikika</th><th class="num"><span class="cx-swatch dashed" style="--c: var(--cx-hand)" />Hand-rolled</th></tr></thead>
        <tbody><tr v-for="r in rows" :key="r[0]"><td>{{ r[0] }}</td><td class="num">{{ r[1] }}</td><td class="num">{{ r[2] }}</td></tr></tbody>
      </table>
      <details style="margin-top: 1rem">
        <summary>What Seikika did, moment by moment ({{ s.notes.length }})</summary>
        <ol class="cx-log" style="margin-top: .5rem">
          <li v-for="(n, i) in notes" :key="i" :data-k="n.kind"><span class="t">{{ (n.t / 1000).toFixed(1) }} s</span><span class="k">{{ n.kind.replace('_', ' ') }}</span><span class="x">{{ n.text }}</span></li>
        </ol>
      </details>
    </template>
  </div>
</template>
