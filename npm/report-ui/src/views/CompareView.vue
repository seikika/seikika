<script setup lang="ts">
/**
 * Select a comparison question and identify the available alternatives.
 * @pageId compare
 * @audience evaluator
 * @task choose-comparison
 * @alternative scorecards - The scorecard index lists individual evaluations.
 */
/**
 * Weigh competing options against a selected set of factors.
 * @pageId compare.detail
 * @audience evaluator
 * @task weigh-evidence
 * @alternative compare - The index helps select the comparison.
 */
/**
 * The comparison pages: every comparison group's factors when sources differ, one comparison's summary, or one
 * factor in detail (`compare`).
 */
import { computed } from "vue";
import { sourceLabel } from "../lib/federation";
import { productName } from "../lib/rings";
import type { Route } from "../lib/routes";
import type { Summary } from "../lib/summary";
import { andList } from "../lib/words";
import type { ReportData } from "../types";
import CompareDetail from "./CompareDetail.vue";
import CompareSummary from "./CompareSummary.vue";
import FactorCards from "./FactorCards.vue";

const props = defineProps<{ data: ReportData; summary: Summary; route: Route }>();
const name = computed(() => props.route.name);
const all = computed(() => props.data.comparisons || {});

// Comparisons from different sources, subjects, peers or verdict rules are separate groups.
const page = computed(() => {
  const D = props.data;
  let names = Object.keys(all.value).sort();
  if (!names.length) return { kind: "none" as const };
  if (D.comparisonSources) {
    const groups = new Map<string, string[]>();
    for (const factor of names) {
      const comparison = all.value[factor];
      const key = JSON.stringify([D.comparisonSources[factor], comparison.subject, comparison.peers, comparison.verdictRule]);
      const group = groups.get(key) ?? [];
      group.push(factor);
      groups.set(key, group);
    }
    if (name.value) {
      names = [...groups.values()].find(group => group.includes(name.value as string)) ?? names;
    } else if (groups.size > 1) {
      return {
        kind: "groups" as const,
        groups: [...groups.values()].map(group => {
          const comparison = all.value[group[0]];
          const who = (id: string) => comparison.titles?.[id] ?? productName(D, id);
          return { group, heading: who(comparison.subject) + " vs " + andList(comparison.peers.map(who)), source: sourceLabel(D, D.comparisonSources?.[group[0]]) };
        }),
      };
    }
  }
  const who = (id: string) => {
    for (const n of names) {
      const t = (all.value[n].titles || {})[id];
      if (t && t !== id) return t;
    }
    return productName(D, id) as string;
  };
  return { kind: "one" as const, names, who };
});
</script>

<template>
  <section v-if="page.kind === 'none'"><div class="empty">No comparative scorecards in this portal.</div></section>
  <div v-else-if="page.kind === 'groups'">
    <section v-for="g in page.groups" :key="g.group[0]">
      <h2>{{ g.heading }}</h2>
      <p class="sub">{{ g.source }}</p>
      <FactorCards :data="data" :names="g.group" />
    </section>
  </div>
  <CompareDetail v-else-if="name" :key="name" :data="data" :name="name" :names="page.names" :who="page.who" />
  <CompareSummary v-else :data="data" :names="page.names" :who="page.who" />
</template>
