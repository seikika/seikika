<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { RelationEdge } from "./relations";

/** Explore the typed, directed links incident to one visible entity. */
interface Props {
  /** Human-readable name of the focused entity, shown above its links. Leave it out where the page already names it. */
  subject?: string;
  /** Authorized incoming and outgoing edges for this observation. */
  edges: RelationEdge[];
}
const props = defineProps<Props>();
const relation = ref("");
watch(() => props.subject, () => { relation.value = ""; });
const types = computed(() => [...new Set(props.edges.map(edge => edge.relation))].sort());
const directions = ["incoming", "outgoing"] as const;
// A direction with no links at all is left out, so a page with only outgoing links shows one column.
const groups = computed(() => directions
  .filter(direction => props.edges.some(edge => edge.direction === direction) || !props.edges.length)
  .map(direction => ({
    direction, edges: props.edges.filter(edge => edge.direction === direction && (!relation.value || edge.relation === relation.value)),
  })));
/** Links of one relation on one line, in the order they first appear. */
function byRelation(edges: RelationEdge[]) {
  const groups = new Map<string, RelationEdge[]>();
  for (const edge of edges) groups.set(edge.relation, [...groups.get(edge.relation) ?? [], edge]);
  return [...groups].map(([relation, list]) => ({ relation, edges: list }));
}
const limit = ref(12);
watch([relation, () => props.subject], () => { limit.value = 12; });
</script>
<template>
  <div class="relation-graph">
    <label v-if="types.length > 1">Relationship
      <select v-model="relation"><option value="">All relationships</option><option v-for="type in types" :key="type">{{ type }}</option></select>
    </label>
    <p v-if="subject"><strong>{{ subject }}</strong></p>
    <div class="relation-neighbors">
      <section v-for="{ direction, edges: neighbors } in groups" :key="direction">
        <h4>{{ direction === 'incoming' ? 'Incoming' : 'Outgoing' }} <small>{{ neighbors.length }}</small></h4>
        <ul><li v-for="group in byRelation(neighbors.slice(0, limit))" :key="group.relation">
          <span>{{ group.relation }}</span> <span aria-hidden="true">{{ direction === 'outgoing' ? '→' : '←' }}</span>
          <template v-for="(edge, index) in group.edges" :key="edge.id"><template v-if="index">, </template><a v-if="edge.href" :href="edge.href">{{ edge.label }}</a><span v-else>{{ edge.label }}</span></template>
        </li></ul><p v-if="!neighbors.length">None</p>
      </section>
    </div>
    <button v-if="groups.some(group => group.edges.length > limit)" type="button" @click="limit += 24">Show more relationships</button>
  </div>
</template>
<style scoped>
.relation-neighbors { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,15rem),1fr)); gap:1rem; }
section { border-inline-start:2px solid var(--line); padding-inline-start:.75rem; min-width:0; overflow-wrap:anywhere; }
h4,p,ul { margin:.25rem 0; } ul { list-style:none; padding:0; } small,li>span:first-child { color:var(--muted); }
</style>
