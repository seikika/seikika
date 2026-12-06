<script setup lang="ts">
/**
 * On a scorecard whose agent-judged rules have no assessment to read: which of them pass for want of
 * anything to fail on, and which fail until one exists (`unassessedNote`).
 */
import { computed } from "vue";
import type { ReportData } from "../types";
import { basisOf } from "../lib/basis";
import { fmt } from "../lib/words";
import BasisBadge from "./BasisBadge.vue";
import RuleLink from "./RuleLink.vue";

const props = defineProps<{ data: ReportData; card: string; scored: number }>();
const view = computed(() => {
  const D = props.data;
  const ids = (D.unassessed || {})[props.card] || [];
  const scores = D.scores[props.card] || {};
  const inScope = ids.filter(id => (scores[id] || {}).level !== "skipped").length;
  if (!inScope) return null;
  const rules = ((D.scorecards || {})[props.card] || {}).rules || {};
  const passing: string[] = [];
  const failing: string[] = [];
  for (const r of Object.keys(rules).filter(r => basisOf(rules[r]) === "judged")) {
    const fails = ids.some(id => {
      const o = ((scores[id] || {}).rules || {})[r];
      return o && o !== "pass";
    });
    (fails ? failing : passing).push(r);
  }
  return {
    lead: (inScope === props.scored ? "No entity here has an" : fmt(inScope) + " of " + fmt(props.scored) + " entities have no") + " agent's assessment yet. ",
    passing, failing,
  };
});
const sep = (i: number, n: number) => i ? (i === n - 1 ? " and " : ", ") : "";
</script>

<template>
  <div v-if="view" class="callout judged-note">
    <span><b>{{ view.lead }}</b>On those, of the <BasisBadge basis="judged" mini /> rules, <template
      v-if="view.passing.length"><template v-for="(r, i) in view.passing" :key="r">{{ sep(i, view.passing.length) }}<RuleLink :card="card" :rule="r" /></template>{{ (view.passing.length === 1 ? " passes" : " pass") + " only because there is nothing to fail on" }}</template><template
      v-if="view.passing.length && view.failing.length">; </template><template
      v-if="view.failing.length"><template v-for="(r, i) in view.failing" :key="r">{{ sep(i, view.failing.length) }}<RuleLink :card="card" :rule="r" /></template>{{ (view.failing.length === 1 ? " fails" : " fail") + " until an assessment exists" }}</template>{{ view.passing.length ? ". A level they reach means nothing has been found, not that a review found nothing." : "." }}</span>
  </div>
</template>
