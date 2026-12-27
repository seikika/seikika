<script setup lang="ts">
import { computed } from "vue";
import { keptInPlace } from "@seikika/ui/place";
import { scorecardRole } from "@seikika/ui/standard-role";
import { buckets, classify, labels, mapHref } from "../lib/briefing";
import { evidenceItems, noReviewYet } from "../lib/entity-scores";
import { title } from "../lib/rings";
import { ruleTitle } from "../lib/rules";
import { plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; id: string; scope?: string; compact?: boolean }>();
const open = keptInPlace("checks " + props.id, false);
// Look up the displayed record directly. A relationship alone says nothing
// about the check result, even when both records share a source location.
const checks = computed(() => Object.entries(props.data.scorecards).flatMap(([name,card]) => {
  const score = props.data.scores?.[name]?.[props.id];
  if (!score || score.level === "skipped") return [];
  const listed = props.data.unassessed?.[name]?.includes(props.id) ?? false;
  const role = scorecardRole(card) ?? undefined;
  return Object.entries(score.rules ?? {}).flatMap(([rule,result]) => {
    const pending = listed || noReviewYet(card.rules?.[rule], evidenceItems(score, rule));
    const listedAs = classify(result,pending,card.rules?.[rule]);
    if (!listedAs) return [];
    // The scorecards on this page call a review that nobody has done "awaiting review", not a failure.
    const state = listedAs === "fail" && noReviewYet(card.rules?.[rule], evidenceItems(score, rule)) ? "vacuous" : listedAs;
    const href = mapHref({scope:props.scope,role},name,listedAs,rule,1,props.id);
    return [{href,state,name,rule}];
  });
}).sort((a,b) => buckets.indexOf(a.state)-buckets.indexOf(b.state)));
const outcomes = computed(() => buckets.flatMap(key => {
  const count = checks.value.filter(c => c.state === key).length;
  return count ? [count+" "+labels[key].toLowerCase()] : [];
}));
const allowed = computed(() => checks.value.length && !props.data.publicCatalog && props.data.viewerMethod !== "guest");
const single = computed(() => props.compact && checks.value.length === 1 ? checks.value[0] : undefined);
</script>

<template>
  <a v-if="allowed && single" class="single" :href="single.href">{{ labels[single.state] }} · {{ ruleTitle(single.name,single.rule) }}</a>
  <details v-else-if="allowed" class="item-checks" :open="open" @toggle="open = ($event.target as HTMLDetailsElement).open">
    <summary>{{ plural(checks.length,"check") }} · {{ outcomes.join(' · ') }}</summary>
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
a.single { border:0; font-size:14px; padding:4px 0; }
span { font-size:14px; }
</style>
