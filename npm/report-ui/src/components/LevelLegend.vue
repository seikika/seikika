<script setup lang="ts">
/** The level key above a scorecard table, with the hatched and dotted swatches when a row draws one (`levelLegend`). */
import { computed } from "vue";
import type { ReportData } from "../types";
import type { Row } from "../lib/summary";
import { provisionalOf, unassessedOf } from "../lib/bars";
import { fill, known } from "../lib/levels";

const props = defineProps<{ data: ReportData; rows: readonly Row[] }>();
const view = computed(() => {
  const rows = props.rows || [];
  const hollow = rows.some(r => !r.compare && unassessedOf(props.data, r.name));
  const unrun = rows.some(r => !r.compare && provisionalOf(props.data, r.name));
  // Only the levels some scorecard here defines; a scorecard's own level names take their metal's colour.
  const used = new Set<string>();
  const own: Record<string, string[]> = {};
  for (const r of rows) {
    if (r.compare) continue;
    for (const l of (r.sc || {}).levels || []) {
      const metal = known(l) || "gold";
      used.add(metal);
      if (known(l) && l !== metal && (own[metal] ??= []).indexOf(l) < 0) own[metal].push(l);
    }
  }
  const levels = ["none", "bronze", "silver", "gold"].filter(l => l === "none" || !used.size || used.has(l)).map(l => {
    const names = (own[l] || []).sort();
    return { level: l, text: l + (names.length ? ", or a scorecard's own level ranked as " + l + ": " + names.map(n => "“" + n + "”").join(", ") : "") };
  });
  return { hollow, unrun, levels };
});
</script>

<template>
  <div class="legend" style="margin-bottom:8px">
    <span v-for="l in view.levels" :key="l.level"><span class="dot" :style="{ background: fill(l.level) }"></span>{{ l.text }}</span>
    <span v-if="view.hollow"><span class="dot hatch" :style="{ '--seg': fill('bronze') }"></span>hatched, on a bar or a pill: not assessed by an agent yet</span>
    <span v-if="view.unrun"><span class="dot dots" :style="{ '--seg': fill('silver') }"></span>◌ dotted, or on a pill: provisional, checks not run in this build</span>
  </div>
</template>
