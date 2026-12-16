<script setup lang="ts">
import { computed } from "vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import { buckets, classify, labels, mapHref } from "../lib/briefing";
import { title } from "../lib/rings";
import { ruleTitle } from "../lib/rules";
import { plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; id: string; scope?: string }>();
// Look up the displayed record directly. A relationship alone says nothing
// about the check result, even when both records share a source location.
const checks = computed(() => Object.entries(props.data.scorecards).flatMap(([name,card]) => {
  const score = props.data.scores?.[name]?.[props.id];
  if (!score || score.level === "skipped") return [];
  const pending = props.data.unassessed?.[name]?.includes(props.id) ?? false;
  const role = scorecardRole(card) ?? undefined;
  return Object.entries(score.rules ?? {}).flatMap(([rule,result]) => {
    const state = classify(result,pending,card.rules?.[rule]);
    if (!state) return [];
    const href = mapHref({scope:props.scope,role},name,state,rule,1,props.id);
    return [{href,state,name,rule}];
  });
}).sort((a,b) => buckets.indexOf(a.state)-buckets.indexOf(b.state)));
const failures = computed(() => checks.value.filter(c => c.state === "fail").length);
</script>

<template>
  <details v-if="checks.length && !data.publicCatalog && data.viewerMethod !== 'guest'" class="item-checks">
    <summary>{{ plural(checks.length,"check") }} on this record · {{ failures }} failed</summary>
    <a v-for="c in checks" :key="c.href" :href="c.href">
      <strong>{{ labels[c.state] }} · {{ ruleTitle(c.name,c.rule) }}</strong>
      <span>{{ title(data,c.name) }} →</span>
    </a>
  </details>
</template>

<style scoped>
.item-checks { overflow-wrap:anywhere; margin-block:.35rem; }
summary { cursor:pointer; font-size:15px; color:var(--fg); font-weight:600; padding:9px 0; }
a { display:flex; align-items:baseline; flex-wrap:wrap; gap:3px 12px; font-size:15px; line-height:1.45; padding:10px 0; border-top:1px solid var(--line); }
span { font-size:14px; }
</style>
