<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { RelationEdge } from "./relations";

/** Explore the typed, directed links incident to one visible entity. */
interface Props {
  /** Human-readable name of the focused entity. */
  subject: string;
  /** Authorized incoming and outgoing edges for this observation. */
  edges: RelationEdge[];
}
const props = defineProps<Props>();
const relation = ref("");
watch(() => props.subject, () => { relation.value = ""; });
const types = computed(() => [...new Set(props.edges.map(edge => edge.relation))].sort());
const directions = ["incoming", "outgoing"] as const;
const groups = computed(() => directions.map(direction => ({
  direction, edges: props.edges.filter(edge => edge.direction === direction && (!relation.value || edge.relation === relation.value)),
})));
const limit = ref(12);
watch([relation, () => props.subject], () => { limit.value = 12; });
</script>
<template>
  <div class="relation-graph">
    <label v-if="types.length > 1">Relationship
      <select v-model="relation"><option value="">All relationships</option><option v-for="type in types" :key="type">{{ type }}</option></select>
    </label>
    <p><strong>{{ subject }}</strong></p>
    <div class="relation-neighbors">
      <section v-for="{ direction, edges: neighbors } in groups" :key="direction">
        <h4>{{ direction === 'incoming' ? 'Incoming' : 'Outgoing' }} <small>{{ neighbors.length }}</small></h4>
        <ul><li v-for="edge in neighbors.slice(0, limit)" :key="JSON.stringify([edge.relation, edge.id])">
          <span>{{ edge.relation }}</span> <span aria-hidden="true">{{ direction === 'outgoing' ? '→' : '←' }}</span>
          <a v-if="edge.href" :href="edge.href">{{ edge.label }}</a><span v-else>{{ edge.label }}</span>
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
