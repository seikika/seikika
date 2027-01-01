<script setup lang="ts">
/**
 * Trace a published relationship and find affected records with failed checks.
 * @pageId overview.network
 * @audience maintainer
 * @task trace-dependency
 * @alternative entity.map - Connections starts from one selected record.
 */
import { useListQuery } from "../lib/list-layout";
import { computed, ref } from "vue";
import type { CatalogReport } from "../types";
import { network } from "../lib/portfolio";
import { relationshipPeerName } from "../lib/entity-relations";
import { entityMapHref } from "../lib/entity-connections";
import { kindTitle } from "../lib/kind-title";
import { relationLabel } from "../lib/relation-labels";
import { hrefTo } from "../lib/nav";
import { catalogEntityPath } from "../lib/routes";

const props = defineProps<{ data: CatalogReport; selection?: string; filter?: string }>();
const search = useListQuery(() => ({ mode: "overview", query: props.filter ? { q: props.filter } : {} }));
const limit = ref(24);
const groups = computed(() => network(props.data));
function key(g: ReturnType<typeof network>[number]) { return JSON.stringify([g.source,g.relation,g.target]); }
const maximum = computed(() => Math.max(1, ...groups.value.map(g => g.pairs.size)));
const failures = computed(() => {
  const counts = new Map<string, number>();
  for (const [card, byItem] of Object.entries(props.data.scores)) {
    if (props.data.comparisons?.[card]) continue;
    for (const [id, score] of Object.entries(byItem)) {
      const n = Object.values(score.rules ?? {}).filter(v => v === "fail").length;
      if (n) counts.set(id,(counts.get(id) ?? 0) + n);
    }
  }
  return counts;
});
const group = computed(() => props.selection ? groups.value.find(g => key(g) === props.selection) : groups.value[0]);
const rows = computed(() => [...(group.value?.pairs.values() ?? [])].filter(pair =>
  pair.some(id => [id, name(id)].some(text => text.toLowerCase().includes(search.value.toLowerCase())))));
function name(id: string) { return relationshipPeerName(props.data,id); }
function label(g: ReturnType<typeof network>[number]) {
  return relationLabel({direction:"outgoing", relation:g.relation}, props.data.kinds?.[g.source]?.display?.relations) || g.relation;
}
</script>
<template>
  <section class="paths">
    <a :href="hrefTo('overview')">← Overview</a>
    <h2>Relationships</h2>
    <p>Choose a relationship to see which items connect. Counts cover published connections. A failed check belongs to the item shown. It may be unrelated to the connection.</p>
    <div class="layout">
      <nav aria-label="Published relationships">
        <a v-for="g in groups" :key="key(g)" :href="hrefTo('overview?view=network&edge=' + encodeURIComponent(key(g)))"
          :aria-current="g === group ? 'page' : undefined">
          <b>{{ kindTitle(data,g.source) }} → {{ kindTitle(data,g.target) }}</b>
          <span>{{ label(g) }} · {{ g.pairs.size }}</span>
          <i aria-hidden="true" :style="{ width: 100*g.pairs.size/maximum+'%' }"></i>
        </a>
      </nav>
      <div v-if="group">
        <h3>{{ kindTitle(data, group.source) }} · {{ label(group) }} → {{ kindTitle(data, group.target) }}</h3>
        <input v-model.trim="search" type="search" aria-label="Find either item" placeholder="Find either item" @input="limit=24" />
        <p role="status">{{ rows.length }} of {{ group.pairs.size }} connections</p>
        <article v-for="[a,b] in rows.slice(0,limit)" :key="JSON.stringify([a,b])">
          <div><a :href="hrefTo(catalogEntityPath(data,a))">{{ name(a) }}</a><small v-if="name(a) !== a">{{ a }}</small>
            <small v-if="failures.has(a)">{{ failures.get(a) }} failed checks</small></div>
          <strong>{{ label(group) }} →</strong>
          <div><a :href="hrefTo(catalogEntityPath(data,b))">{{ name(b) }}</a><small v-if="name(b) !== b">{{ b }}</small>
            <small v-if="failures.has(b)">{{ failures.get(b) }} failed checks</small></div>
          <a :href="entityMapHref(b, undefined, a)">Trace connections</a>
        </article>
        <button v-if="limit < rows.length" class="sk-button" @click="limit+=24">Show more</button>
      </div>
      <p v-else>This selection has no visible connections. Choose another relationship or return to the overview.</p>
    </div>
  </section>
</template>
<style scoped>
.paths { overflow-wrap:anywhere }
.layout {display:grid;grid-template-columns:minmax(210px,29%) 1fr;gap:28px;align-items:start}
nav {max-height:66vh;overflow:auto;padding:4px}
nav a {display:grid;gap:4px;padding:12px;border-block-end:1px solid var(--line)}
nav i {background:currentColor;height:4px;border-radius:4px}
nav a[aria-current] {outline:2px solid currentColor;outline-offset:-2px}
article {display:grid;grid-template-columns:1fr auto 1fr;gap:12px;border-top:1px solid var(--line);padding:16px 0;align-items:center}
article small {display:block;color:var(--fail);font-weight:600}
article strong {color:var(--muted);font-size:14px}
article > a:last-child {grid-column:3;font-size:14px}
input {padding:8px;max-width:100%;background:transparent;color:inherit;border:1px solid var(--muted);border-radius:6px}
@media(max-width:800px){.layout,article {grid-template-columns:1fr} article > a:last-child{grid-column:auto} nav {max-height:204px}}
</style>
