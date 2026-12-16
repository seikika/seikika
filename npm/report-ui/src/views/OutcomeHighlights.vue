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
  <div v-if="leaders.length" class="fd-highlights">
    <a v-for="{key,row,n,denominator,ties} in leaders" :key="key" :href="href(row,key)">
      <b><i :data-state="key" />{{ labels[key] }}</b>
      <strong>{{ fmt(n) }} / {{ fmt(denominator) }}</strong>
      <div class="fd-scale" aria-hidden="true"><i :data-state="key" :style="{width:100*n/denominator+'%'}" /></div>
      <span>{{ title(row) }}</span>
      <small>{{ detail(row,key) }} →</small>
      <small v-if="ties > 1">One of {{ ties }} tied by count</small>
    </a>
  </div>
</template>
