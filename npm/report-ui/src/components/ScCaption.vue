<script setup lang="ts">
/**
 * One summary of a scorecard row wherever a list shows it: scope, share at its own top level, and the
 * levels that may not hold, so a list never reads better than the scorecard's page (`scCaption`).
 */
import { computed } from "vue";
import type { ReportData } from "../types";
import type { Row } from "../lib/summary";
import { provisionalOf, unassessedOf } from "../lib/bars";
import { idleLowestMark, levelName } from "../lib/campaigns";
import { kindCount, scorecardSplit } from "../lib/kinds";
import { fmt, plural } from "../lib/words";

const props = defineProps<{ data: ReportData; row: Row; split?: boolean }>();
const view = computed(() => {
  const r = props.row;
  const D = props.data;
  const fullKind = props.split && r.sc.kind && r.total === D.catalog[r.sc.kind]?.length;
  const head = (r.sc.kind ? kindCount(D, r.sc.kind, r.total) + (fullKind ? scorecardSplit(D, r.sc.kind) : "") : plural(r.total, "entity", "entities")) + (r.total > r.scored ? ", " + fmt(r.total - r.scored) + " not in scope" : "");
  return {
    head: head + (r.scored ? " · " + r.topShare + "% at the top level (" + levelName(r.top || "top") + ")" : " · not scored yet"),
    prov: provisionalOf(D, r.name),
    unj: unassessedOf(D, r.name),
    idle: idleLowestMark(D, r.name),
  };
});
</script>

<template>
  {{ view.head }}<span v-if="view.prov" class="provisional" title="Their levels hold only if the checks not run in this build pass; drawn dotted in the bar">{{ " · " + fmt(view.prov) + " provisional (checks not run)" }}</span><span
    v-if="view.unj" class="unjudged-n" title="No agent has assessed them yet, so their agent-judged rules pass or fail for want of anything to read; drawn hatched in the bar">{{ " · " + fmt(view.unj) + " not assessed by an agent (hatched)" }}</span><span v-if="view.idle">{{ " · " + view.idle }}</span>
</template>
