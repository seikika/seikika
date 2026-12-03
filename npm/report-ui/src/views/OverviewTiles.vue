<script setup lang="ts">
/** The overview's numbers: checks passing, entities at the top level, scorecards with entities at none and campaigns on target (`tiles`). */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import CheckBar from "../components/CheckBar.vue";
import KpiPips from "../components/KpiPips.vue";
import MedalIcon from "../components/MedalIcon.vue";
import { campaignStanding } from "../lib/campaigns";
import { kindCount } from "../lib/kinds";
import { known } from "../lib/levels";
import { LADDER } from "../lib/rules";
import { share as shareOf, type Summary } from "../lib/summary";
import { andList, fmt } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary; campaignNames: readonly string[] }>();
const view = computed(() => {
  const D = props.data;
  const S = props.summary;
  const campaigns = D.campaigns || {};
  const c = S.checks;
  const total = c.pass + c.vacuous + c.fail + c.unknown;
  const checkParts = [
    { cls: "pass", n: c.pass, name: "pass" },
    { cls: "fail", n: c.fail, name: "fail" },
    { cls: "unknown", n: c.unknown, name: "not run" },
    { cls: "vacuous", n: c.vacuous, name: "not assessed" },
  ];
  const checkLine = checkParts.map(p => fmt(p.n) + " " + p.name).join(", ");
  const on = props.campaignNames.filter(n => campaignStanding(D, campaigns[n]) === "on").length;
  const debt = S.rows.filter(r => r.none > 0 && !r.compare).length;
  const scoredEntities = Object.keys(S.worst).length;
  const tops = new Set(S.rows.filter(r => !r.compare).map(r => known((r.sc.levels || []).slice(-1)[0]) || "gold"));
  const topList = LADDER.filter(l => tops.has(l));
  const unjudged = new Set<string>();
  for (const card of Object.keys(D.unassessed || {})) {
    const rows = (D.scores || {})[card] || {};
    for (const id of (D.unassessed || {})[card]) if (rows[id] && rows[id].level !== "skipped") unjudged.add(id);
  }
  // Counted per entity, one numerous kind can carry the figure; say so when it is a large share.
  const perKind: Record<string, number> = {};
  for (const id of Object.keys(S.worst)) {
    const k = S.kindOf[id] || "";
    perKind[k] = (perKind[k] || 0) + 1;
  }
  const bigKind = Object.entries(perKind).sort((a, b) => b[1] - a[1])[0];
  return {
    total, checkParts, checkLine, on, debt, scoredEntities, topList,
    pct: shareOf(c.pass, total),
    checkLabel: checkLine + ", of " + fmt(total) + " checks",
    topMedal: topList[topList.length - 1] || "gold",
    golden: S.atTop.length,
    goldUnjudged: S.atTop.filter(id => unjudged.has(id)).length,
    kindNote: bigKind && bigKind[0] && bigKind[1] * 3 >= scoredEntities && Object.keys(perKind).length > 1 ? "Counted per entity; the largest group is " + kindCount(D, bigKind[0], bigKind[1]) + "." : null,
  };
});
</script>

<template>
  <div v-if="view.total || view.scoredEntities || campaignNames.length" class="tiles">
    <a v-if="view.total" :href="hrefTo('scorecards')" class="tile good"><CheckBar :parts="view.checkParts" :label="view.checkLabel" /><div><strong>{{ view.pct + "%" }}</strong><span>{{ view.checkLine }}<small class="tile-note">{{ "of " + fmt(view.total) + " checks. The four counts add up to that total." }}</small></span></div></a>
    <a v-if="view.scoredEntities" :href="hrefTo('catalog')" class="tile "><MedalIcon :level="view.topMedal" :size="40" /><div><strong>{{ fmt(view.golden) }}</strong><span>{{ "of " + fmt(view.scoredEntities) + " scored entities are at the top level of every scorecard that rates them" }}<small
      v-if="view.topList.length > 1" class="tile-note">{{ "Top levels differ by scorecard: " + andList(view.topList) + "." }}</small><small v-if="view.goldUnjudged" class="tile-note">{{ fmt(view.goldUnjudged) + " of those still await an agent's assessment" }}</small><small
      v-if="view.kindNote" class="tile-note">{{ view.kindNote }}</small></span></div></a>
    <a v-if="view.scoredEntities" :href="hrefTo('scorecards')" :class="'tile ' + (view.debt ? 'bad' : 'good')"><MedalIcon :level="view.debt ? 'none' : 'gold'" :size="40" /><div><strong>{{ String(view.debt) }}</strong><span>{{ view.debt === 1 ? "scorecard has entities at none" : view.debt ? "scorecards have entities at none" : "scorecards with entities at none" }}</span></div></a>
    <a v-if="campaignNames.length" :href="hrefTo('campaigns')" :class="'tile ' + (view.on === campaignNames.length ? 'good' : '')"><KpiPips :on="view.on" :total="campaignNames.length" :label="view.on + ' of ' + campaignNames.length + ' campaigns on target'" /><div><strong>{{ view.on + " of " + campaignNames.length }}</strong><span>campaigns on target</span></div></a>
  </div>
</template>
