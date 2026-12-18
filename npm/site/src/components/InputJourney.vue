<script setup lang="ts">
import { computed, ref } from 'vue';

const readers = ref(3);
const policy = ref('prefer-existing');
const state = ref('empty');
const stopped = computed(() =>
  policy.value !== 'live' &&
  (state.value === 'expired' || (policy.value === 'require-existing' && state.value === 'empty')));
const queries = computed(() => {
  if (stopped.value) return 0;
  if (policy.value === 'live') return readers.value;
  return state.value === 'valid' ? 0 : 1;
});
const summary = computed(() => {
  if (stopped.value) return state.value === 'expired'
    ? 'Stopped · 0 queries · 0 scores · The measurement expired. Verify the source before requesting a refresh.'
    : 'Stopped · 0 queries · 0 scores · Collect and verify the inventory before requiring reuse.';
  const n = queries.value;
  const saved = readers.value - n;
  const action = n === 1 ? '1 query, then reuse' : n === 0 ? '0 queries, all reused' : n + ' queries';
  return [action, readers.value + ' scored reports',
    saved === 1 ? '1 fewer query than live' : saved + ' fewer queries than live'].join(' · ');
});
</script>

<template>
  <section class="pipeline" aria-label="Inventory query simulator">
    <div class="controls">
      <label>Reports
        <select v-model.number="readers">
          <option v-for="n in [2, 3, 4, 5, 6]" :key="n" :value="n">{{ n }}</option>
        </select>
      </label>
      <label>Policy
        <select v-model="policy">
          <option>live</option>
          <option>prefer-existing</option>
          <option>require-existing</option>
        </select>
      </label>
      <label>Initial cache
        <select v-model="state">
          <option value="empty">Empty</option>
          <option value="valid">Valid</option>
          <option value="expired">Expired</option>
        </select>
      </label>
    </div>
    <div class="runs" aria-hidden="true">
      <div class="row labels"><span>Report</span><span>Inventory</span><span>Decision</span></div>
      <div v-for="i in readers" :key="i" class="row">
        <strong>{{ i }}</strong>
        <span class="step" :class="{ stop: stopped, query: i <= queries }">
          {{ stopped ? 'Rejected' : i <= queries ? 'SQL query' : 'Reuse' }}
        </span>
        <span>{{ stopped ? 'No score' : 'Score rules' }}</span>
      </div>
    </div>
    <p role="status" aria-atomic="true">{{ summary }}</p>
  </section>
</template>

<style scoped>
.pipeline { border: 1px solid var(--sl-color-gray-4); border-radius: .75rem; padding: clamp(.7rem,3vw,1.3rem); }
.pipeline * { margin: 0; }
.controls { display:flex; flex-wrap:wrap; gap:.75rem; }
label { font-size:.9rem; font-weight:600; flex:1 0 auto; }
select { display:block; margin-top:.25rem!important; width:100%; color:var(--sl-color-white); background:var(--sl-color-bg); border:1px solid var(--sl-color-gray-3); border-radius:.4rem; padding:.5rem; font:inherit; font-weight:400; }
select:focus-visible { outline:3px solid var(--sl-color-text-accent); outline-offset:2px; }
.runs { margin-block:1.1rem; display:grid; gap:.4rem; }
.row { display:grid; grid-template-columns:1fr 1.7fr 1.4fr; align-items:center; text-align:center; font-size:clamp(.8rem,2vw,.95rem); gap:.35rem; }
.labels { color:var(--sl-color-gray-2); font-weight:600; }
.step { position:relative; padding:.3rem; border-radius:.35rem; background:var(--sl-color-gray-6); color:var(--sl-color-white); border:1px solid var(--sl-color-gray-4); }
.step::before,.step::after { position:absolute; content:''; top:50%; width:clamp(.5rem,3vw,1.6rem); border-top:2px solid var(--sl-color-gray-3); }
.step::before { right:100%; }
.step::after { left:100%; }
.query { background:var(--sl-color-accent-high); color:var(--sl-color-accent-low); }
.stop { border:2px dashed currentColor; }
.stop::after { display:none; }
p { border-top:1px solid var(--sl-color-gray-4); padding-top:.8rem; color:var(--sl-color-white); font-weight:600; }
</style>
