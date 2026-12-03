<script setup lang="ts">
/** Above a scorecard's page: its breadcrumb and a picker to switch scorecard. */
import { hrefTo, go } from "../lib/nav";
import { computed, ref, watch } from "vue";
import { enc } from "../lib/href";
import { title } from "../lib/rings";
import type { Summary } from "../lib/summary";
import { plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary; active: string }>();
const groups = computed(() => [false, true].map(cmp => {
  const D = props.data;
  const group = props.summary.rows.filter(r => !!r.compare === cmp);
  return {
    cmp,
    label: cmp ? plural(group.length, "comparison factor") : plural(group.length, "scorecard"),
    options: group.map(r => {
      const c = cmp ? (D.comparisons || {})[r.name] || null : null;
      const debt = c ? (c.verdict || {})[(c.peers || [])[0]] || "not measured" : r.none > 0 ? r.none + " at none" : r.bronze > 0 ? r.bronze + " at bronze" : r.scored && r.topShare === 100 ? "top level" : r.scored ? "clear" : "not scored";
      return { name: r.name, text: title(D, r.name) + " (" + debt + ")" };
    }),
  };
}).filter(g => g.options.length));
// The open scorecard is selected as a property, not an attribute, as the built picker did.
const picked = ref(props.active);
watch(() => props.active, active => { picked.value = active; });
function pick() {
  go("scorecard/" + enc(picked.value));
}
</script>

<template>
  <nav class="crumb" aria-label="Breadcrumb"><a :href="hrefTo('scorecards')">Scorecards</a>{{ " / " + title(data, active) }}</nav>
  <label class="picker"><span class="sub">Scorecard</span><select v-model="picked" aria-label="Scorecard" @change="pick">
    <optgroup v-for="g in groups" :key="String(g.cmp)" :label="g.label"><option v-for="o in g.options" :key="o.name" :value="o.name">{{ o.text }}</option></optgroup>
  </select></label>
</template>
