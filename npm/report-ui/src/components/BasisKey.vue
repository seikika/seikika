<script setup lang="ts">
/** What the two bases mean, with how many rules each covers when counts are given (`basisKey`). */
import { computed } from "vue";
import { BASIS } from "../lib/basis";
import { plural } from "../lib/words";
import BasisBadge from "./BasisBadge.vue";

const props = defineProps<{ counts?: { measured?: number; judged?: number } | null; noun?: string }>();
const only = computed(() => {
  const c = props.counts;
  return c && (c.measured || 0) + (c.judged || 0) > 0 && !(c.measured && c.judged) ? (c.measured ? "measured" : "judged") : null;
});
const other = computed(() => only.value === "measured" ? "judged" : "measured");
</script>

<template>
  <div v-if="only && counts" class="basis-key one" role="note" aria-label="How a rule is decided">
    <div><BasisBadge :basis="only" /><span><b>{{ (counts[only] === 1 ? "" : "All ") + plural(counts[only], noun || "rule") + ". " }}</b>{{ BASIS[only].desc + " None here is " + BASIS[other].label.toLowerCase() + "." }}</span></div>
  </div>
  <div v-else class="basis-key" role="note" aria-label="How a rule is decided">
    <div v-for="b in (['measured', 'judged'] as const)" :key="b"><BasisBadge :basis="b" /><span><b v-if="counts">{{ plural(counts[b] || 0, noun || "rule") + ". " }}</b>{{ BASIS[b].desc }}</span></div>
  </div>
</template>
