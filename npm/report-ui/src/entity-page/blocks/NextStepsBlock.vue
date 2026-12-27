<script setup lang="ts">
/**
 * What to do next, as one numbered list across every scorecard, from the core's decision
 * (views[id].next). Each step names the level it unlocks: checks to run before a level holds come
 * first, then the rules that stand between the entity and its next level, fewest first. A rule
 * shows its fix; its evidence opens on demand. Each names the scorecard's owner, who sets the bar:
 * in a federated view, often another team.
 */
import { computed } from "vue";
import { principalLabel } from "@seikika/ui/entity";
import BasisBadge from "../../components/BasisBadge.vue";
import EvidenceList from "../../components/EvidenceList.vue";
import LevelBadge from "../../components/LevelBadge.vue";
import RichText from "../../components/RichText.vue";
import RuleLink from "../../components/RuleLink.vue";
import { basisOf } from "../../lib/basis";
import { evidenceItems } from "../../lib/entity-scores";
import { enc } from "../../lib/href";
import { ownLevel } from "../../lib/levels";
import { hrefTo } from "../../lib/nav";
import { catalogEntityPath } from "../../lib/routes";
import { title } from "../../lib/rings";
import { fixFor } from "../../lib/standing";
import { plural } from "../../lib/words";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
/** A judged rule names the criteria that failed. Each has a page with the reason and what to change. */
const findings = computed(() => {
  const { data, id } = props.ctx;
  const out = new Map<string, string>();
  for (const [finding, entity] of Object.entries(data.entities ?? {})) {
    const { subject, criterion } = entity.fields ?? {};
    if (finding.startsWith("finding:") && subject === id && typeof criterion === "string") out.set(criterion, finding);
  }
  return out;
});
/** What follows the criterion in brackets says how old the review is. */
function findingOf(item: string) {
  const finding = findings.value.get(item.split(" (")[0]);
  return finding && hrefTo(catalogEntityPath(props.ctx.data, finding));
}
const steps = computed(() => {
  const { data, id, kind } = props.ctx;
  return Object.entries(data.views?.[id]?.next ?? {})
    .filter(([card, n]) => data.scorecards[card] && (n.state === "blocked" || n.state === "unrun"))
    .map(([card, n]) => {
      const sc = data.scorecards[card];
      const score = data.scores[card]?.[id];
      // A step to run checks confirms the level the scorer reports; a blocked step reaches the next one.
      const level = n.state === "unrun" ? score?.level ?? "none" : n.level ?? "none";
      return {
        card, state: n.state, level, rung: ownLevel(data, kind, level, card), owner: sc.owner,
        cardTitle: title(data, card), cardHref: hrefTo("scorecard/" + enc(card)),
        rules: (n.rules ?? []).map(rule => ({
          rule, fix: sc.rules?.[rule]?.fix, basis: basisOf(sc.rules?.[rule]) as "measured" | "judged",
          evidence: score ? evidenceItems(score, rule) : [],
        })),
      };
    })
    // Checks to run come first: until they run, the level shown may not hold.
    .sort((a, b) => Number(b.state === "unrun") - Number(a.state === "unrun") || a.rules.length - b.rules.length);
});
</script>

<template>
  <ol class="next-steps">
    <li v-for="s in steps" :key="s.card" class="next-step" :data-state="s.state" :data-scorecard="s.card">
      <h4 class="next-step-head">{{ s.state === "unrun" ? "Confirm " : "Reach " }}<LevelBadge :level="s.level" :label="'level ' + s.rung" />{{ " on " }}<a :href="s.cardHref">{{ s.cardTitle }}</a></h4>
      <p class="next-step-lead">
        <template v-if="s.state === 'unrun'">Run {{ s.rules.length === 1 ? "the check" : "the " + s.rules.length + " checks" }} that didn't run in this build, then <code>seikika report</code> again. The level holds only if {{ s.rules.length === 1 ? "it passes" : "they pass" }}.</template>
        <template v-else>{{ s.rules.length === 1 ? "One rule keeps it from this level" : plural(s.rules.length, "rule") + " keep it from this level" }}<template v-if="s.owner"> (bar set by <span :title="s.owner">{{ principalLabel(s.owner) }}</span>)</template>.</template>
      </p>
      <ul class="next-step-rules">
        <li v-for="r in s.rules" :key="r.rule" :class="s.state === 'unrun' ? 'unrun' : 'fail'">
          <span class="next-step-rule"><span class="ladder-mark" aria-hidden="true">{{ s.state === "unrun" ? "?" : "✕" }}</span><RuleLink :card="s.card" :rule="r.rule" /><span class="sr">{{ s.state === "unrun" ? ": didn't run" : ": fails" }}</span>{{ " " }}<BasisBadge :basis="r.basis" mini="tip" /></span>
          <span v-if="r.fix" class="next-step-fix"><RichText :text="fixFor(r.fix, ctx.id)" /></span>
          <details v-if="r.evidence.length" class="next-step-evidence"><summary>{{ s.state === "unrun" ? "Why it didn't run" : "Where: " + plural(r.evidence.length, "item") }}</summary><EvidenceList :items="r.evidence" :link-of="findingOf" /></details>
        </li>
      </ul>
    </li>
  </ol>
</template>
