<script setup lang="ts">
/**
 * Why an entity holds the level it does on one scorecard: each level of the ladder, lowest first,
 * with its checks and their outcome in four words (passes, fails, didn't run, awaiting review). The
 * level it holds is marked "here"; a level that rests on checks not run or reviewed yet, "not confirmed".
 * `compact` draws one mark per check, grouped by level, for a summary row.
 */
import { computed } from "vue";
import RuleLink from "../components/RuleLink.vue";
import { fill, ink } from "../lib/levels";
import { OUTCOME_WORDS, ladderOf, rungTone, rungWords, type CardStanding, type Outcome } from "../lib/standing";
import type { Score, ScorecardDef } from "../types";

const props = defineProps<{ sc: ScorecardDef; score: Score; scName: string; unjudged: boolean; standing: CardStanding; compact?: boolean }>();
const MARK: Record<Outcome, string> = { pass: "✓", fail: "✕", unrun: "?", review: "◇" };
const rungs = computed(() => ladderOf(props.sc, props.score, props.unjudged).map(r => ({
  ...r,
  words: rungWords(r),
  here: r.level !== "" && r.level === props.standing.level && props.standing.state !== "skipped" && props.standing.state !== "none",
  name: r.level || "Other",
})));
const confirmed = computed(() => props.standing.state === "held" || props.standing.state === "top");
const summary = computed(() => rungs.value.map(r => r.name + ": " + r.words).join("; "));
</script>

<template>
  <span v-if="compact" class="ladder-marks" role="img" :aria-label="summary">
    <span v-for="r in rungs" :key="r.level" class="ladder-marks-rung" :title="r.name + ': ' + r.words" :style="{ '--lv-fill': fill(r.level || 'none') }">
      <i v-for="c in r.rules" :key="c.rule" :class="c.outcome" aria-hidden="true"></i>
    </span>
  </span>
  <ol v-else class="ladder" :aria-label="'Levels of ' + scName">
    <li v-for="r in rungs" :key="r.level" class="ladder-rung" :data-here="r.here ? (confirmed ? 'held' : 'unconfirmed') : undefined"
      :style="{ '--lv-fill': fill(r.level || 'none'), '--lv-ink': ink(r.level || 'none') }">
      <div class="ladder-head">
        <span class="ladder-dot" aria-hidden="true"></span><span class="ladder-level">{{ r.name }}</span>
        <span v-if="r.here" class="ladder-here">{{ confirmed ? "here" : "not confirmed" }}</span>
      </div>
      <ul class="ladder-checks">
        <li v-for="c in r.rules" :key="c.rule" :class="'ladder-check ' + c.outcome">
          <span class="ladder-mark" aria-hidden="true">{{ MARK[c.outcome] }}</span>
          <RuleLink :card="scName" :rule="c.rule" /><span v-if="c.basis === 'judged'" class="ladder-judged" title="Judged by an agent" aria-hidden="true"> ✦</span>
          <span class="sr">{{ ": " + OUTCOME_WORDS[c.outcome] + (c.basis === "judged" ? ", judged by an agent" : "") }}</span>
        </li>
      </ul>
      <p :class="'ladder-words ' + rungTone(r)">{{ r.words }}</p>
    </li>
  </ol>
</template>
