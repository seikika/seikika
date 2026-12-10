<script setup lang="ts">
/** On a scorecard's entity row: what its next level needs, what more is failing and how many rules pass. */
import { computed } from "vue";
import BasisBadge from "../components/BasisBadge.vue";
import { basisOf } from "../lib/basis";
import { levelName, nextLevel } from "../lib/campaigns";
import { KNOWN } from "../lib/levels";
import { ruleTitle } from "../lib/rules";
import { blockers, isFailing, isPassing } from "../lib/status";
import type { Score, ScorecardDef } from "../types";
import NowrapLast from "./NowrapLast.vue";

const props = defineProps<{ sc: ScorecardDef; active: string; score: Score }>();
const view = computed(() => {
  const { sc, score: r } = props;
  const outs = Object.entries(r.rules || {});
  const failing = outs.filter(ro => isFailing(ro[1])).length;
  const next = nextLevel(sc, r.level);
  const need = next ? blockers(sc, r, next) : [];
  const later = failing - need.length;
  const unrun = outs.filter(ro => ro[1] === "unknown").length;
  return {
    need,
    head: next ? (KNOWN.indexOf(next) >= 0 ? next.charAt(0).toUpperCase() + next.slice(1) : levelName(next)) + " needs: " : "",
    lead: need.length || failing || (sc.trait && unrun) ? "" : "✓ all pass",
    tail: (later > 0 ? (need.length ? " · " : "") + later + " more for higher levels" : "") + " · " + outs.filter(ro => isPassing(ro[1])).length + " of " + outs.length + " pass",
    unrun,
  };
});
</script>

<template>
  <span v-if="score.level === 'skipped'" class="tally sub">not rated: outside this scorecard's scope</span>
  <span v-else class="tally"><b v-if="view.need.length" :class="score.level === 'none' ? 'bad' : ''">{{ view.head }}<span v-for="(n, i) in view.need.slice(0, 2)" :key="n" class="nr"><NowrapLast :text="ruleTitle(active, n)"><BasisBadge
    :basis="basisOf((sc.rules || {})[n])" mini /></NowrapLast>{{ i < Math.min(view.need.length, 2) - 1 ? ", " : "" }}</span>{{ view.need.length > 2 ? " +" + (view.need.length - 2) : "" }}</b>{{ view.lead + view.tail }}<span
    v-if="view.unrun" class="provisional">{{ " · " + view.unrun + (sc.trait ? " unknown" : " not run") }}</span></span>
</template>
