<script setup lang="ts">
/**
 * What the kind's word means in this view (`term-note`): who stewards a shared term, what each
 * source calls it, or whose kind a distinct or colliding term is (views[id].term).
 */
import { computed } from "vue";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const term = computed(() => props.ctx.data.views?.[props.ctx.id]?.term);
/** Sources that call the term by another name, as "kumo calls it a Workload". */
const aliases = computed(() => (term.value?.uses ?? []).filter(u => u.kind !== term.value?.name));
const sentence = computed(() => {
  const t = term.value;
  if (!t) return "";
  const owner = t.qualifier ? `${t.qualifier}'s` : "this portal's";
  switch (t.meaning) {
    case "shared": return t.steward ? `${t.name} is a shared term, stewarded by ${t.steward}.` : `${t.name} is a shared term.`;
    case "inherited": return `${t.name} is inherited: each portal here uses its parent's definition.`;
    case "distinct": return `This is ${owner} ${t.name}. Other portals define a ${t.name} of their own, and this view keeps them apart.`;
    case "collision": return `More than one portal declares ${t.name} with a different owner or definition. This is ${owner} ${t.name}, kept separate from the others.`;
    default: return `${t.name} is ${owner} own kind.`;
  }
});
</script>

<template>
  <p class="entity-note term-note">
    {{ sentence }}
    <template v-for="a in aliases" :key="a.portal"> {{ a.portal }} calls it a {{ a.kind }}.</template>
  </p>
</template>
