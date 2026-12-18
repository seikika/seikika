<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';

// The rendered example stays readable even when scripts can't run.
const ready = ref(false);
onMounted(() => { ready.value = true; });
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
  if (policy.value === 'live') return n + ' queries · ' + readers.value + ' scored reports · Live ignores the cache.';
  const action = n === 1 ? '1 query, then reuse' : '0 queries, all reused';
  return [action, readers.value + ' scored reports',
    saved === 1 ? '1 fewer query than live' : saved + ' fewer queries than live'].join(' · ');
});
</script>

<template>
  <section class="pipeline" aria-label="Inventory query simulator">
    <div class="controls">
      <label>Reports
        <select v-model.number="readers" :disabled="!ready">
          <option v-for="n in [2, 3, 4, 5, 6]" :key="n" :value="n">{{ n }}</option>
        </select>
      </label>
      <label>Policy
        <select v-model="policy" :disabled="!ready">
          <option>live</option>
          <option>prefer-existing</option>
          <option>require-existing</option>
        </select>
      </label>
      <label>Initial cache
        <select v-model="state" :disabled="!ready">
          <option value="empty">Empty</option>
          <option value="valid">Valid</option>
          <option value="expired">Expired</option>
        </select>
      </label>
    </div>
    <p role="status" aria-atomic="true">{{ summary }}</p>
    <table aria-label="Inventory decisions by report">
      <thead>
        <tr>
          <th scope="col">Report</th>
          <th scope="col">Inventory</th>
          <th scope="col">Decision</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="i in readers" :key="i">
          <th scope="row">{{ i }}</th>
          <td>
            <span class="step" :class="{ stop: stopped, query: i <= queries }">
              {{ stopped ? 'Rejected' : i <= queries ? 'SQL query' : 'Reuse' }}
            </span>
          </td>
          <td>{{ stopped ? 'No score' : 'Score rules' }}</td>
        </tr>
      </tbody>
    </table>
  </section>
</template>

<style scoped>
.pipeline { border: 1px solid var(--sl-color-gray-4); border-radius: .75rem; padding: clamp(.7rem,3vw,1.3rem); }
.pipeline * { margin: 0; }
.controls { display:flex; flex-wrap:wrap; gap:.75rem; }
label { font-size:.9rem; font-weight:600; flex:1 0 auto; }
select { display:block; margin-top:.25rem!important; width:100%; color:var(--sl-color-white); background:var(--sl-color-bg); border:1px solid var(--sl-color-gray-3); border-radius:.4rem; padding:.5rem; font:inherit; font-weight:400; }
select:focus-visible { outline:3px solid var(--sl-color-text-accent); outline-offset:2px; }
.pipeline table { display:table; table-layout:fixed; width:100%; border-collapse:separate; border-spacing:0 .4rem; font-size:clamp(.8rem,2vw,.95rem); }
.pipeline th, .pipeline td { padding:0; text-align:center; border:none; vertical-align:middle; }
thead th { color:var(--sl-color-gray-2); font-weight:600; }
thead th:first-child { width:24%; }
thead th:last-child { width:35%; }
.step { display:block; position:relative; padding:.3rem; border-radius:.35rem; background:var(--sl-color-gray-6); color:var(--sl-color-white); border:1px solid var(--sl-color-gray-4); }
.step::before,.step::after { position:absolute; content:''; top:50%; width:clamp(.5rem,3vw,1.6rem); border-top:2px solid var(--sl-color-gray-3); }
.step::before { right:100%; }
.step::after { left:100%; }
.query { background:var(--sl-color-accent-high); color:var(--sl-color-accent-low); }
.stop { border:2px dashed currentColor; }
.stop::after { display:none; }
.pipeline p { margin-block:1rem .5rem; border-top:1px solid var(--sl-color-gray-4); padding-top:.8rem; color:var(--sl-color-white); font-weight:600; }
</style>
