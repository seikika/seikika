<script setup lang="ts">
/** What moves one entity up a level on one scorecard, or why it shows no level yet (`nextStep`). */
import { computed } from "vue";
import BasisBadge from "../components/BasisBadge.vue";
import LevelBadge from "../components/LevelBadge.vue";
import { unrunWords } from "../lib/bars";
import { basisOf } from "../lib/basis";
import { nextLevel } from "../lib/campaigns";
import { ruleTitleOf } from "../lib/rules";
import { blockers } from "../lib/status";
import type { RuleDef, Score, ScorecardDef } from "../types";
import NowrapLast from "./NowrapLast.vue";

const props = defineProps<{ sc: ScorecardDef; score: Score }>();
const basis = (rule: RuleDef | undefined): "measured" | "judged" => basisOf(rule);
const view = computed(() => {
  const { sc, score } = props;
  const order = sc.levels || [];
  const here = order.indexOf(score.level);
  const unsure = Object.keys(score.rules || {})
    .filter(n => score.rules[n] === "unknown" && order.indexOf(((sc.rules || {})[n] || {}).level) <= here)
    .sort();
  // A check below the reported level that did not run means the level is not established.
  // Do not show that level, and do not offer the rules above it as the next step.
  if (unsure.length) return { kind: "unrun" as const, unsure, words: unrunWords(sc, unsure) };
  const next = nextLevel(sc, score.level);
  if (!next) return { kind: "top" as const };
  const need = blockers(sc, score, next);
  if (!need.length) return null;
  const rule = sc.rules?.[need[0]];
  if (need.length === 1) return { kind: rule?.check?.includes("cards.") ? "cards" as const : "one" as const, next, need, basis: basis(rule) };
  return { kind: "many" as const, next, need, basis: basis(rule) };
});
</script>

<template>
  <div v-if="view?.kind === 'unrun'" class="callout" style="background:color-mix(in srgb,var(--unknown) 12%,var(--card))">
    <span>{{ view.words + " Next: run " }}<span v-for="(n, i) in view.unsure" :key="n">{{ (i ? (i === view.unsure.length - 1 ? " and " : ", ") : "") + ruleTitleOf(sc, n) }}</span>{{ ", then " }}<code>seikika report</code>{{ " again. This scorecard shows no medal until they run." }}</span>
  </div>
  <div v-else-if="view?.kind === 'top'" class="callout done">✓ Top level reached: every rule passes.</div>
  <div v-else-if="view?.kind === 'cards'" class="callout near"><span><b>Required for </b><LevelBadge :level="view.next" />{{ " · “" + ruleTitleOf(sc, view.need[0]) + "” depends on the levels and ceilings of the contributing scorecards." }}</span></div>
  <div v-else-if="view?.kind === 'one'" class="callout near"><span><b>One rule from </b><LevelBadge :level="view.next" />{{ " · pass “" + ruleTitleOf(sc, view.need[0]) + "” " }}<BasisBadge :basis="view.basis" mini="tip" />{{ " and this entity moves up a level." }}</span></div>
  <div v-else-if="view?.kind === 'many'" class="callout"><span><b>Next: </b><LevelBadge :level="view.next" />{{ " needs: " }}<span v-for="(n, i) in view.need" :key="n" class="nr"><NowrapLast :text="ruleTitleOf(sc, n)"><BasisBadge :basis="basis(sc.rules?.[n])" mini="tip" /></NowrapLast>{{ i < view.need.length - 1 ? ", " : "" }}</span>.</span></div>
</template>
