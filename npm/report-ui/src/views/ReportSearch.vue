<script setup lang="ts">
import { computed } from "vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import type { ReportData } from "../types";
import { matches } from "../lib/list-filter";
import { ruleTitle } from "../lib/rules";
import { title } from "../lib/rings";
import { hrefTo } from "../lib/nav";
import { enc } from "../lib/href";

const props = defineProps<{data: ReportData; query:string}>();
const hits = computed(() => Object.entries(props.data.scorecards).flatMap(([name,card]) => {
  const label = title(props.data,name);
  const meta = scorecardRole(card) === "meta";
  const rows: { label:string; href:string; type:string }[] = [];
  if (matches(props.query,label,name)) {
    rows.push({label, href:hrefTo("scorecard/"+enc(name)), type:meta ? "Meta-standard" : "Scorecard"});
  }
  for (const key of Object.keys(card.rules ?? {})) {
    const rule = ruleTitle(name,key);
    if (matches(props.query,rule,key)) rows.push({
      label:rule, href:hrefTo("rule/"+enc(name)+"/"+enc(key)), type:(meta ? "Meta · " : "")+label,
    });
  }
  return rows;
}));
</script>

<template>
  <div v-if="hits.length" class="matches">
    <h3>Matching standards · {{ hits.length }}</h3>
    <a v-for="hit in hits.slice(0,6)" :key="hit.href" :href="hit.href">{{ hit.label }} <small>{{ hit.type }} →</small></a>
    <details v-if="hits.length > 6">
      <summary>Show {{ hits.length - 6 }} more</summary>
      <a v-for="hit in hits.slice(6)" :key="hit.href" :href="hit.href">{{ hit.label }} <small>{{ hit.type }} →</small></a>
    </details>
  </div>
</template>

<style scoped>
.matches { margin-block:1rem; overflow-wrap:anywhere; }
.matches a, .matches summary { display:block; padding:.55rem 0; border-top:1px solid var(--line); }
.matches a small { color:var(--muted); font-size:.9em; margin-inline-start:.4rem; }
</style>
