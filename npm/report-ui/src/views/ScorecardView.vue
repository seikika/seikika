<script setup lang="ts">
/**
 * Determine which requirements keep a record from reaching the next level.
 * @pageId scorecard
 * @audience owner
 * @task inspect-attainment
 * @alternative rule - A rule page explains one requirement.
 */
/** One scorecard's page beside the list of every scorecard (`scorecard`). Without a name, the one with most debt. */
import { computed } from "vue";
import { basisCounts } from "../lib/basis";
import { title } from "../lib/rings";
import type { Route } from "../lib/routes";
import type { Summary } from "../lib/summary";
import type { ReportData } from "../types";
import ScorecardBody from "./ScorecardBody.vue";
import ScorecardIntro from "./ScorecardIntro.vue";
import ScorecardSidebar from "./ScorecardSidebar.vue";

const props = defineProps<{ data: ReportData; summary: Summary; route: Route }>();
const active = computed(() => {
  const name = props.route.name;
  return name && props.data.scorecards[name] ? name : props.summary.rows[0]?.name;
});
// A new route draws the page afresh: its list scroll, filters and open rows start over.
const key = computed(() => JSON.stringify([active.value, props.route.query ?? {}]));
const detailClass = computed(() => {
  const counts = basisCounts(props.data.scorecards[active.value as string]?.rules);
  return counts.judged || !counts.measured ? "" : "allmeasured";
});
</script>

<template>
  <section v-if="!active"><div class="empty">No scorecards in this report.</div></section>
  <div v-else class="split">
    <section><ScorecardSidebar :key="key" :data="data" :summary="summary" :active="active" /></section>
    <section :class="detailClass">
      <ScorecardIntro :key="key" :data="data" :summary="summary" :active="active" />
      <div class="head"><h2>{{ title(data, active) }}</h2><code class="sub">{{ active }}</code></div>
      <ScorecardBody :key="key" :data="data" :summary="summary" :route="route" :active="active" />
    </section>
  </div>
</template>
