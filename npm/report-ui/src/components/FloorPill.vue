<script setup lang="ts">
/**
 * A scorecard's weakest level as a pill, hollow with the hatched or dotted glyph when at least half
 * the entities holding it hold it only for want of an assessment or of checks not run (`floorPill`).
 */
import { computed } from "vue";
import type { ReportData } from "../types";
import { unrunIn } from "../lib/bars";
import { floorOf } from "../lib/rules";
import { fmt } from "../lib/words";
import LevelBadge from "./LevelBadge.vue";

const props = defineProps<{ data: ReportData; name: string }>();
const view = computed(() => {
  const floor = floorOf(props.data, props.name);
  const level = floor || "none";
  if (!floor || floor === "none") return { level };
  const sc = (props.data.scorecards || {})[props.name];
  const rows = (props.data.scores || {})[props.name] || {};
  const un = new Set((props.data.unassessed || {})[props.name] || []);
  let at = 0, unj = 0, unr = 0;
  for (const id of Object.keys(rows)) {
    if (id.indexOf("/demo/") >= 0 || rows[id].level !== floor) continue;
    at++;
    if (un.has(id)) unj++;
    else if (unrunIn(sc, rows[id]).length) unr++;
  }
  if (!at || (unj + unr) * 2 < at) return { level };
  const judged = unj >= unr;
  return {
    level,
    vacuous: judged ? "unjudged" as const : "unrun" as const,
    label: "level " + floor + ", may not hold: " + fmt(unj + unr) + " of " + fmt(at) + (judged ? " not assessed" : " provisional"),
    title: fmt(unj + unr) + " of " + fmt(at) + " entities at " + floor + (judged ? " are not assessed by an agent yet" : " rest on checks not run in this build") + ", so this level may not hold",
  };
});
</script>

<template>
  <LevelBadge :level="view.level" :vacuous="view.vacuous" :label="view.label" :title="view.title" />
</template>
