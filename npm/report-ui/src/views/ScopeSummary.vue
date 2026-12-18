<script setup lang="ts" generic="K extends string">
import { computed } from "vue";
import { fmt } from "../lib/words";

const props = defineProps<{
  total: number;
  states: readonly K[];
  counts: Record<K,number>;
  labels: Record<K,string>;
  link?: (key:K) => string;
  current?: K;
}>();
const present = computed(() => props.states.filter(k => props.counts[k] > 0));
</script>

<template>
  <div v-if="total" class="scope-summary">
    <div class="bar" aria-hidden="true">
      <i v-for="k in present" :key="k" :data-bucket="k" :style="{flex:counts[k]}"></i>
    </div>
    <div class="legend-row">
      <template v-for="k in present" :key="k">
        <a v-if="link" :data-bucket="k" :aria-current="current === k ? 'true' : undefined" :href="link(k)">
          <b>{{ fmt(counts[k]) }}</b> {{ labels[k] }}
        </a>
        <span v-else :data-bucket="k"><b>{{ fmt(counts[k]) }}</b> {{ labels[k] }}</span>
      </template>
    </div>
  </div>
</template>

<style scoped>
.scope-summary { min-width:0; margin-block:.65rem; font-size:.9rem; font-variant-numeric:tabular-nums; }
.scope-summary [data-bucket=skipped] { --hue:repeating-linear-gradient(125deg,#687588 0 3px,#bbc5d1 3px 6px); }
.bar { display:flex; height:.65rem; overflow:hidden; border-radius:.25rem; }
.bar i,.legend-row>*::before { background:var(--hue); }
.legend-row { display:flex; flex-wrap:wrap; gap:.15rem 1rem; margin-top:.45rem; }
.legend-row>* { display:inline-flex; gap:.3rem; min-height:28px; align-items:center; color:var(--fg); }
.legend-row>*::before { content:""; width:.6rem; height:.6rem; border-radius:.15rem; }
.legend-row a[aria-current] { font-weight:700; text-decoration:underline 3px; text-underline-offset:4px; }
@media print { .legend-row a { text-decoration:none; } }
</style>
