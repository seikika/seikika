<script setup lang="ts">
/** On a scorecard's entity row: what its next level needs, what more is failing and how many rules pass. */
import { computed } from "vue";
import BasisBadge from "../components/BasisBadge.vue";
import { basisOf } from "../lib/basis";
import { levelName, nextLevel } from "../lib/campaigns";
import { KNOWN } from "../lib/levels";
import { ruleTitle } from "../lib/rules";
import { classify } from "../lib/briefing";
import { blockers, isFailing, isHidden } from "../lib/status";
import type { Score, ScorecardDef } from "../types";
import NowrapLast from "./NowrapLast.vue";

const props = defineProps<{ sc: ScorecardDef; active: string; score: Score; unjudged?: boolean }>();
const view = computed(() => {
  const { sc, score: r } = props;
  // Level kept but no rules: this reader may not see the rule results. Say so, rather than render
  // "0 of 0 pass" as if nothing applied (the entity's own page shows the same with EntityScores).
  const hidden = isHidden(r);
  const outs = Object.entries(r.rules || {});
  const failing = outs.filter(ro => isFailing(ro[1])).length;
  const next = nextLevel(sc, r.level);
  const need = next ? blockers(sc, r, next) : [];
  const later = failing - need.length;
  const outcomes = outs.map(([rule, value]) => classify(value, !!props.unjudged, sc.rules?.[rule], r.evidence?.[rule])).filter(Boolean);
  const unrun = outcomes.filter(o => o === "unknown").length;
  const passed = outcomes.filter(o => o === "pass").length;
  const waived = outcomes.filter(o => o === "waived").length;
  const pending = outcomes.filter(o => o === "vacuous").length;
  const all = passed && passed === outcomes.length;
  const tally = [later > 0 && later + " more for higher levels", passed + " of " + outcomes.length + " pass",
    waived && waived + " waived", pending && pending + " not assessed"].filter(Boolean);
  return {
    need,
    hidden,
    head: next ? (KNOWN.indexOf(next) >= 0 ? next.charAt(0).toUpperCase() + next.slice(1) : levelName(next)) + " needs: " : "",
    lead: all ? "✓ all pass" : "",
    tail: (all || need.length ? " · " : "") + tally.join(" · "),
    unrun,
  };
});
</script>

<template>
  <span v-if="score.level === 'skipped'" class="tally sub">not rated: outside this scorecard's scope</span>
  <span v-else-if="view.hidden" class="tally sub">rule results not shown to you</span>
  <span v-else class="tally"><b v-if="view.need.length" :class="score.level === 'none' ? 'bad' : ''">{{ view.head }}<span v-for="(n, i) in view.need.slice(0, 2)" :key="n" class="nr"><NowrapLast :text="ruleTitle(active, n)"><BasisBadge
    :basis="basisOf((sc.rules || {})[n])" mini /></NowrapLast>{{ i < Math.min(view.need.length, 2) - 1 ? ", " : "" }}</span>{{ view.need.length > 2 ? " +" + (view.need.length - 2) : "" }}</b>{{ view.lead + view.tail }}<span
    v-if="view.unrun" class="provisional">{{ " · " + view.unrun + (sc.trait ? " unknown" : " not run") }}</span></span>
</template>
