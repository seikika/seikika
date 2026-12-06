<script setup lang="ts">
/** A campaign's progress to its target, with a target tick (`goalBar`). Rings are kept for a track's share at the top level. */
import { computed } from "vue";
import { plural } from "../lib/words";

const props = defineProps<{ state: string; pct: number; target: number; big?: boolean; each?: readonly { met?: boolean; rated?: number }[] }>();
const view = computed(() => {
  const empty = props.state === "empty";
  const each = props.each || [];
  const parts = each.some(p => (p.rated || 0) > 0) ? each.length : 0;
  const met = each.filter(p => p.met).length;
  return {
    empty, parts, met,
    on: props.state === "on" || (empty && parts > 0 && met === parts),
    label: empty ? (parts ? met + " of " + plural(parts, "scorecard") + (met === parts ? " at the target of " : " toward the target of ") + props.target + "%, each scored on its own" : "not scored yet") : props.pct + "% of entities meet the goal; target " + props.target + "%",
  };
});
</script>

<template>
  <div :class="'cprog' + (big ? ' big' : '') + (view.on ? ' on' : '')" role="img" :aria-label="view.label">
    <b>{{ view.empty ? (view.parts ? view.met + " of " + view.parts + (big ? " scorecards" : "") : "—") : pct + "%" }}</b>
    <div v-if="!view.empty" class="gb"><span :style="{ width: Math.max(0, Math.min(100, pct)) + '%' }"></span><i :style="{ left: 'calc(' + target + '% - 1px)' }"></i></div>
    <small>{{ view.empty ? (view.parts ? (view.met === view.parts ? "at target" : "target " + target + "%") : "not scored yet") : "target " + target + "%" }}</small>
  </div>
</template>
