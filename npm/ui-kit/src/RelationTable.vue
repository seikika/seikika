<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { RelationRow } from "./relations";

/** Native table with expandable branches, numeric totals and optional binned observations. */
interface Props {
  /** Forest of display rows with stable keys. */
  rows: RelationRow[];
  /** Accessible name shown above the table. */
  caption: string;
  /** Label describing the time window and units of each series. */
  seriesLabel?: string;
  /** Heading for the optional numeric column. */
  countLabel?: string;
  /** Start with the top-level branches open. */
  expandRoots?: boolean;
}
const props = defineProps<Props>();
const open = ref(new Set<string>(props.expandRoots ? props.rows.map(row => row.key) : []));
const limit = ref(60);
watch(() => props.rows, () => { limit.value = 60; });
function toggle(key: string) {
  if (open.value.has(key)) open.value.delete(key);
  else open.value.add(key);
}
const peak = computed(() => {
  let maximum = 1;
  const pending = [...props.rows];
  while (pending.length) {
    const row = pending.pop()!;
    for (const value of row.series ?? []) maximum = Math.max(maximum, value);
    for (const child of row.children ?? []) pending.push(child);
  }
  return maximum;
});
const visible = computed(() => {
  const result: { row: RelationRow; depth: number }[] = [];
  const stack = props.rows.map(row => ({ row, depth: 0 })).reverse();
  while (stack.length && result.length <= limit.value) {
    const item = stack.pop()!;
    result.push(item);
    if (open.value.has(item.row.key)) {
      const children = item.row.children ?? [];
      for (let i = children.length - 1; i >= 0; i--) stack.push({ row: children[i], depth: item.depth + 1 });
    }
  }
  return result;
});
</script>

<template>
  <table class="relation-table">
    <caption>{{ caption }}</caption>
    <thead><tr><th scope="col">Name</th><th v-if="countLabel" scope="col">{{ countLabel }}</th><th v-if="seriesLabel" scope="col">{{ seriesLabel }}</th></tr></thead>
    <tbody><tr v-for="{ row, depth } in visible.slice(0, limit)" :key="row.key">
      <th scope="row"><div class="relation-label" :style="{ paddingInlineStart: Math.min(depth, 10) * .8 + 'rem' }">
        <span v-if="depth" class="relation-level">Level {{ depth + 1 }}. </span>
        <button v-if="row.children?.length" type="button" :aria-expanded="open.has(row.key)" @click="toggle(row.key)">
          <span aria-hidden="true">{{ open.has(row.key) ? '▾' : '▸' }}</span> {{ row.label }}
        </button>
        <a v-if="row.href && row.children?.length" :href="row.href" :aria-label="'Explore ' + row.label">Explore</a>
        <a v-else-if="row.href" :href="row.href">{{ row.label }}</a><span v-else-if="!row.children?.length">{{ row.label }}</span>
        <small v-if="row.context">{{ row.context }}</small>
      </div></th>
      <td v-if="countLabel">{{ row.count?.toLocaleString() ?? '—' }}</td>
      <td v-if="seriesLabel">
        <span v-if="row.series?.some(Boolean)" class="relation-series" role="img"
          :aria-label="seriesLabel + ': ' + row.series.join(', ')" :title="seriesLabel + ': ' + row.series.join(', ')">
          <i v-for="(n, i) in row.series" :key="i" :style="{ height: (n / peak) * 100 + '%' }"></i>
        </span><span v-else aria-label="No observations in this period">—</span>
      </td>
    </tr></tbody>
  </table>
  <button v-if="visible.length > limit" type="button" @click="limit += 60">Show more rows</button>
</template>

<style scoped>
.relation-level { position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%); }
.relation-table { width:100%; border-collapse:collapse; font-variant-numeric:tabular-nums; }
caption { text-align:start; font-weight:650; padding-block:.55rem; }
th,td { border-bottom:1px solid var(--line); padding:.45rem .35rem; text-align:start; vertical-align:middle; }
thead th,small { color:var(--muted); font-weight:400; }
tbody th { font-weight:500; overflow-wrap:anywhere; }
.relation-label button { font:inherit; color:inherit; border:0; background:transparent; text-align:start; cursor:pointer; }
small { display:block; }
.relation-series { display:inline-flex; width:4rem; height:1.25rem; gap:2px; align-items:flex-end; }
.relation-series i { flex:1; background:var(--accent); }
</style>
