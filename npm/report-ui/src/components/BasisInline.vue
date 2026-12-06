<script setup lang="ts">
/** One basis for every rule: the badge and its count, in the line that says what a scorecard rates (`basisInline`). */
import { computed } from "vue";
import { plural } from "../lib/words";
import BasisBadge from "./BasisBadge.vue";

const props = defineProps<{ counts: { measured?: number; judged?: number } | null | undefined; noun?: string }>();
const only = computed(() => {
  const c = props.counts;
  return c && (c.measured || 0) + (c.judged || 0) > 0 && !(c.measured && c.judged) ? (c.measured ? "measured" : "judged") : null;
});
</script>

<template>
  <span v-if="only && counts" class="basis-inline">{{ " · " }}<BasisBadge :basis="only" />{{ " " + (counts[only] === 1 ? "its one " + (noun || "rule") : "all " + plural(counts[only], noun || "rule")) }}<template v-if="only === 'judged'">: an agent's assessment is the evidence, so whether one exists and still holds counts too</template></span>
</template>
