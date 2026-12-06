<script setup lang="ts">
/** Beside a scorecard's name in any list: whether an agent's judgement decides some of its rules (`judgedMark`). */
import { computed } from "vue";
import type { ReportData } from "../types";
import { BASIS, basisCounts } from "../lib/basis";
import BasisBadge from "./BasisBadge.vue";
import BasisIcon from "./BasisIcon.vue";

const props = defineProps<{ data: ReportData; name: string; iconOnly?: boolean }>();
const view = computed(() => {
  const n = basisCounts(((props.data.scorecards || {})[props.name] || {}).rules);
  if (!n.judged && !n.measured) return null;
  return {
    basis: n.judged ? "judged" as const : "measured" as const,
    judged: n.judged > 0,
    text: n.judged ? (n.measured ? n.judged + " of " + (n.judged + n.measured) + " rules are" : "Every rule is") + " agent-judged: " + BASIS.judged.desc : "Every rule is measured: " + BASIS.measured.desc,
  };
});
</script>

<template>
  <template v-if="view">
    <span v-if="iconOnly" :class="'bicon ' + view.basis" :title="view.text" role="img" :aria-label="view.judged ? 'has agent-judged rules' : 'every rule measured'"><BasisIcon :basis="view.basis" /></span>
    <BasisBadge v-else :basis="view.basis" mini :title="view.text" />
  </template>
</template>
