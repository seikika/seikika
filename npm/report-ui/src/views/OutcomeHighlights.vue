<script setup lang="ts" generic="T, K extends string">
import { computed } from "vue";
import { fmt } from "../lib/words";

const props = defineProps<{
  rows: readonly T[];
  outcomes: readonly K[];
  labels: Record<K, string>;
  count: (row:T, key:K) => number;
  total: (row:T) => number;
  title: (row:T) => string;
  href: (row:T, key:K) => string;
  detail: (row:T, key:K) => string;
}>();

// The host owns the counting unit and the available states. Never add across
// rows. A scorecard can represent several checks on one item.
const leaders = computed(() => props.outcomes.flatMap(key => {
  const n = props.rows.reduce((max,row) => Math.max(max, props.count(row,key)), 0);
  if (!n) return [];
  const ties = props.rows.filter(row => props.count(row,key) === n);
  const row = ties[0];
  return [{key, row, n, denominator:props.total(row), ties:ties.length}];
}));
</script>

<template>
  <div v-if="leaders.length" class="outcome-strip">
    <div class="fd-highlights">
      <a v-for="{key,row,n,denominator,ties} in leaders" :key="key" :href="href(row,key)">
        <b><i :data-highlight="key" />{{ labels[key] }}</b>
        <strong>{{ fmt(n) }} / {{ fmt(denominator) }}</strong>
        <div class="fd-scale" aria-hidden="true"><i :data-highlight="key" :style="{width:100*n/denominator+'%'}" /></div>
        <span>{{ title(row) }}</span>
        <small>{{ detail(row,key) }} →</small>
        <small v-if="ties > 1">One of {{ ties }} tied by count</small>
      </a>
    </div>
  </div>
</template>

<style scoped>
.outcome-strip { container:outcomes / inline-size; min-width:0; margin-block:1rem; }
.fd-highlights {
  display:grid; grid-template-columns:repeat(auto-fit,minmax(11rem,1fr));
  background:var(--color-ink); color:var(--color-on-ink); overflow:hidden;
  border:1px solid var(--line); border-radius:1rem; font-size:1rem; line-height:1.52;
  font-variant-numeric:tabular-nums; overflow-wrap:anywhere;
}
.fd-highlights a {
  display:flex; flex-direction:column; gap:.2rem; min-width:0; padding:1.25rem;
  color:inherit; font-weight:550; text-decoration:none;
}
a+a { box-shadow:inset 1px 0 #ffffff26; }
a:hover { background:#ffffff12; }
a:hover strong { text-decoration:underline; }
a:focus-visible { outline-offset:-5px; outline-color:currentColor; }
strong { font-size:1.7rem; letter-spacing:-.03em; }
.fd-highlights :is(b,small) { font-size:.89rem; color:#deddd4; }
.fd-scale { height:.75rem; background:#ffffff26; margin-block:.35rem; overflow:hidden; border-radius:.22rem; }
.fd-scale i { display:block; height:100%; border-radius:0; }
[data-highlight] { display:inline-block; background:var(--swatch); width:.7rem; height:.7rem; border-radius:3px; margin-right:.4rem; }
[data-highlight=pass] { --swatch:#5ecfa7; }
[data-highlight=fail] { --swatch:#ff8e68; }
[data-highlight=skipped] { --swatch:#a7b4bf; background:repeating-linear-gradient(125deg,var(--swatch) 0 3px,#bbc5d1 3px 5px); }
[data-highlight=unknown] { --swatch:#f9cc59; }
[data-highlight=vacuous] { --swatch:#85c7ff; }
[data-highlight=waived] { --swatch:#bfc8d3; }
@container outcomes (max-width:48rem) {
  .fd-highlights { grid-template-columns:1fr; }
  .fd-highlights a { display:grid; grid-template-columns:1fr auto; align-items:center; gap:0 .75rem; padding:.6rem 1rem; }
  strong { font-size:1.35rem; }
  a>span { grid-column:1/-1; font-size:.92rem; }
  a+a { border-top:1px solid #ffffff33; }
  .fd-scale { grid-column:1/-1; height:.65rem; margin-block:.25rem; }
}
@media print { .fd-highlights,.fd-highlights :is(small,b) { color:var(--fg); background:transparent; } }
</style>
