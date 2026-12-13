<script setup lang="ts">
/** One entity on a scorecard's page: its level, name and tally, opening to its next step and rules. */
import { hrefTo } from "../lib/nav";
import { computed, ref } from "vue";
import LevelBadge from "../components/LevelBadge.vue";
import LevelPill from "../components/LevelPill.vue";
import { unrunIn } from "../lib/bars";
import { enc } from "../lib/href";
import { shortId } from "../lib/rings";
import { unassessedIn } from "../lib/tracks";
import type { ReportData, Score } from "../types";
import NextStep from "./NextStep.vue";
import RuleResults from "./RuleResults.vue";
import ScorecardEntityTally from "./ScorecardEntityTally.vue";

const props = defineProps<{ data: ReportData; active: string; id: string; score: Score }>();
const sc = computed(() => props.data.scorecards[props.active]);
const unjudged = computed(() => unassessedIn(props.data, props.active, props.id));
const short = computed(() => shortId(props.id));
const tail = computed(() => (/[^\s\-/]+$/.exec(short.value) || [""])[0]);
// The body is built the first time the row opens.
const built = ref(false);
function toggle(event: Event) {
  if ((event.currentTarget as HTMLDetailsElement).open) built.value = true;
}
</script>

<template>
  <details class="ent" @toggle="toggle">
    <summary>
      <LevelBadge v-if="score.level === 'skipped'" :level="score.level" />
      <LevelPill v-else :level="score.level" :unassessed="unjudged" :unrun="unrunIn(sc, score)" :quiet="!unjudged" />
      <span class="name">{{ short.replace(/[^\s\-/]+$/, "") }}<span :class="/[^\s\-/]{25,}$/.test(short) ? 'tail long' : 'tail'">{{ tail }}<span class="chev">›</span></span><small v-if="short !== id" :title="id">{{ id }}</small></span>
      <ScorecardEntityTally :unjudged="unjudged" :sc="sc" :active="active" :score="score" />
    </summary>
    <div v-if="built" class="ent-body">
      <NextStep :sc="sc" :score="score" />
      <RuleResults :data="data" :sc="sc" :score="score" :sc-name="active" :unjudged="unjudged" :id="id" />
      <p style="margin:12px 0 0"><a :href="hrefTo('entity/' + enc(id))">{{ "Open " + short + " across every scorecard →" }}</a></p>
    </div>
  </details>
</template>
