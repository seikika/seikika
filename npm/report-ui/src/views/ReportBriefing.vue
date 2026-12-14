<script setup lang="ts">
import { computed } from "vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import { byRule, labels, mapHref, type Brief } from "../lib/briefing";
import { campaignStanding } from "../lib/campaigns";
import { hrefTo } from "../lib/nav";
import { title } from "../lib/rings";
import { ruleTitle } from "../lib/rules";
import { share } from "../lib/summary";
import { fmt, plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; brief: Brief; mixed: boolean; scope?: string; level?: string }>();
const category = computed(() => props.brief.rows.every(row => scorecardRole(props.data.scorecards[row.name]) === "meta")
  ? "Meta-standards" : "Work standards");
const campaignLine = computed(() => {
  const active = Object.values(props.data.campaigns ?? {}).filter(c => c.status !== "draft" && !c.draft);
  if (!active.length) return "";
  const states = active.map(c => campaignStanding(props.data, c));
  const behind = states.filter(s => s === "off").length;
  const missing = states.filter(s => s === "empty").length;
  return [behind && behind + " behind target", missing && missing + " without a score"].filter(Boolean).join(" · ") || "All on target";
});
const priority = computed(() => props.brief.first);
const leaders = computed(() => props.brief.rows.filter(r => r.counts[priority.value]).slice(0, 3));
const affected = computed(() => new Map(leaders.value.map(row => [
  row.name, new Set(byRule(props.data, row.name, priority.value).flatMap(([, ids]) => ids)).size,
])));
const focus = computed(() => byRule(props.data, props.brief.lead.name, priority.value)[0]);
const action = {
  fail: "Investigate", unknown: "Run", vacuous: "Assess", waived: "Review the exception for", pass: "Inspect",
};
function printBrief() { window.print(); }
</script>

<template>
  <section class="briefing" aria-label="Check outcomes">
    <div class="paper">{{ data.portal }} · Executive brief</div>
    <div class="strip">
      <h2>{{ category }} <span v-if="data.snapshot != null">· Snapshot #{{ data.snapshot }}</span></h2>
      <button type="button" class="sk-button" data-size="sm" @click="printBrief">Print brief / PDF</button>
    </div>
    <p v-if="data.editionNote">{{ data.editionNote }}</p>
    <p v-if="scope">{{ data.sources?.[scope]?.title ?? scope }}</p>
    <div class="spread">
      <div>
        <div class="verdict">
          <strong>{{ share(brief.sum.pass, brief.sum.total) }}%</strong>
          <div>Checks passed<small>{{ fmt(brief.sum.pass) }} of {{ fmt(brief.sum.total) }}</small></div>
        </div>
        <div class="proportion" aria-hidden="true">
          <i v-for="k in brief.columns" :key="k" :data-bucket="k" :style="{ flex: brief.sum[k] }"></i>
        </div>
        <div class="keys">
          <a v-for="k in brief.columns" :key="k" :data-bucket="k"
            :href="mapHref(scope, undefined, k)">
            <b>{{ fmt(brief.sum[k]) }}</b> {{ labels[k] }}
          </a>
        </div>
        <p>One check per rule and item across {{ plural(brief.rows.length, 'scorecard') }}.
          <template v-if="level">Repository level <b>{{ level }}</b>.</template>
          <template v-if="mixed"> Meta-standards are scored separately.</template>
        </p>
        <p v-if="!data.sources && !data.viewer && !data.editionNote && data.snapshot != null">Scope · {{ data.portal }} only. This snapshot includes no source list.</p>
        <p v-if="campaignLine"><a :href="hrefTo('campaigns')">{{ mixed ? "Work campaigns" : "Active campaigns" }}</a> · {{ campaignLine }}</p>
      </div>
      <div :data-bucket="priority" class="leaders">
        <h3>{{ labels[priority] }} · largest counts</h3>
        <a v-for="row in leaders" :key="row.name" :href="mapHref(scope, row.name, priority)">
          <span>{{ title(data, row.name) }}<small v-if="affected.get(row.name) !== row.counts[priority]">Across {{ plural(affected.get(row.name) ?? 0, "item") }}</small></span>
          <b>{{ fmt(row.counts[priority]) }}</b>
          <i :style="{ width: 100 * row.counts[priority] / brief.lead.counts[priority] + '%' }"></i>
        </a>
        <a class="investigate" :href="mapHref(scope, brief.lead.name, priority, focus[0])">{{ action[priority] }} “{{ ruleTitle(brief.lead.name, focus[0]) }}” · {{ plural(focus[1].length, 'item') }} →</a>
      </div>
    </div>
    <div class="paths">
      <label><input class="include-inventory" type="checkbox" /> Include inventory in print</label>
      <a :href="mapHref(scope)">Explore check map →</a>
      <a :href="hrefTo('catalog')">Browse inventory</a>
      <a v-if="!data.sources && Object.values(data.entities ?? {}).some(item => item.relations?.out?.length)" :href="hrefTo('overview?view=network')">Trace relationships</a>
      <a v-if="!data.sources && !data.viewer" :href="hrefTo('overview?view=history')">Compare snapshots</a>
      <a v-if="data.readerEvidence" :href="hrefTo('overview?view=study')">Product &amp; design study · {{ data.readerEvidence.successes }}/{{ data.readerEvidence.attempts }} tasks</a>
      <a v-if="mixed" :href="hrefTo('scorecards?role=meta')">Meta-standards</a>
      <a v-if="!campaignLine && Object.keys(data.campaigns ?? {}).length" :href="hrefTo('campaigns')">Campaigns</a>
    </div>
    <div class="paper">
      <h3>Decision for this snapshot</h3>
      <p>Start with {{ title(data, brief.lead.name) }}. {{ action[priority] }} the rule “{{ ruleTitle(brief.lead.name, focus[0]) }}” for {{ plural(focus[1].length, 'item') }}. Open the check map in {{ data.portal }} to inspect the evidence.</p>
      <p v-if="brief.sum.unknown || brief.sum.vacuous">Before sign-off, collect missing evidence.
        <template v-if="brief.sum.unknown">Run {{ plural(brief.sum.unknown, 'outstanding check') }}.</template>
        <template v-if="brief.sum.vacuous">{{ ' Complete ' }}{{ plural(brief.sum.vacuous, 'pending assessment') }}.</template>
      </p>
      <h3>Reading the numbers</h3>
      <p>Each applicable result counts once. Skips and comparisons are excluded. Only explicit passes count toward the percentage. A waiver may satisfy a level without proving a pass. Checks marked as unrun or unassessed stay in the denominator. Counts show volume, so check severity before allocating work.</p>
    </div>
  </section>
</template>

<style scoped>
.briefing { overflow-wrap:anywhere; font-variant-numeric:tabular-nums; }
.strip,.keys,.paths,.verdict { display:flex; align-items:center; flex-wrap:wrap; gap:6px 16px; }
.strip { justify-content:space-between; }
.strip h2,.leaders h3,.paper { font-size:14px; margin:0; }
.strip span,small,.briefing p { color:var(--muted); font-weight:400; font-size:14px; }
.spread { display:grid; grid-template-columns:1fr 1fr; gap:30px; margin:16px 0; }
.spread > div { min-width:0; }
.verdict { font-size:18px; font-weight:650; line-height:1.4; }
.verdict strong { font-size:clamp(48px,6vw,78px); letter-spacing:-.055em; line-height:1; }
small,.leaders a i { display:block; }
.proportion { display:flex; height:12px; gap:2px; overflow:hidden; border-radius:4px; margin:14px 0; }
.proportion i,.leaders i { background:var(--hue); min-width:2px; }
.keys,.paths,.leaders { font-size:14px; }
.keys a { display:inline-flex; align-items:center; min-height:28px; gap:5px; color:var(--fg); }
.keys a::before { content:"";width:9px;height:9px;background:var(--hue);border-radius:2px; }
.briefing p { margin:8px 0 0; }
.leaders { border-inline-start:1px solid var(--line); padding-inline-start:24px; }
.leaders a { display:grid; grid-template-columns:1fr auto; align-items:center; gap:3px 12px; padding:6px 0; }
.leaders i { grid-column:1/-1; height:5px; border-radius:3px; }
.leaders a.investigate { display:block; font-weight:650; margin-top:4px; }
.paths { padding-top:10px; border-top:1px solid var(--line); }
.paths a { padding-block:5px; }
.paths a:first-child { font-weight:700; margin-inline-end:auto; }
.paper { display:none; }
@media screen and (max-width:860px) {
  .spread { grid-template-columns:100%; gap:12px; }
  .leaders { padding:12px 0 0; border:0; border-top:1px solid var(--line); }
}
@media print {
  .strip button,.paths { display:none; }
  .briefing { padding:0; border:0; print-color-adjust:exact; }
  .spread { grid-template-columns:100%; gap:16px; }
  .leaders { padding:0; border:0; }
  .leaders a.investigate { display:none; }
  .leaders a,.keys a,.briefing p a { color:inherit; text-decoration:none; }
  .paper { display:block; }
  .paper:first-child { font-size:25px; font-weight:700; margin-bottom:8px; }
  .paper h3 { margin:24px 0 6px; border-top:1px solid var(--line); padding-top:14px; }
}
</style>
