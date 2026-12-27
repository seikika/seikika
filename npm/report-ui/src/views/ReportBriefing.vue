<script setup lang="ts">
import { computed } from "vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import { byRule, labels, mapHref, type Brief } from "../lib/briefing";
import { campaignStanding } from "../lib/campaigns";
import { hrefTo } from "../lib/nav";
import { title } from "../lib/rings";
import { isComparative, ruleTitle } from "../lib/rules";
import EditionLabel from "./EditionLabel.vue";
import ScopeSummary from "./ScopeSummary.vue";
import OutcomeHighlights from "./OutcomeHighlights.vue";
import { enc } from "../lib/href";
import { share, type Summary } from "../lib/summary";
import { fmt, plural } from "../lib/words";
import { useReading, useWorkspace } from "../lib/workspace";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; brief: Brief; meta?: Brief["sum"]; scope?: string; repo: Summary["repo"]; full: boolean }>();
const reading = useReading();
const workspace = useWorkspace();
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
/** Scorecards that scored nothing are in no count here, which a reader would otherwise take for complete. */
const silent = computed(() => {
  if (props.scope !== undefined || reading()) return [];
  const counted = new Set(props.brief.rows.map(row => row.name));
  const meta = category.value === "Meta-standards";
  return Object.entries(props.data.scorecards).filter(([name, card]) => !counted.has(name) && !isComparative(props.data, name) && (scorecardRole(card) === "meta") === meta).map(([name]) => name);
});
const priority = computed(() => props.brief.first);
const nextCount = computed(() => {
  const repo = props.repo;
  if (!repo?.next) return 0;
  const target = repo.ladder.indexOf(repo.next);
  return repo.constituents.filter(c => repo.ladder.indexOf(c.level) >= target).length;
});
const capped = computed(() => props.repo?.holding.filter(r => r.level === r.top) ?? []);
const featured = ["fail","unknown","vacuous","pass"] as const;
const captions = { fail: "Most failures", unknown: "Most unrun checks", vacuous: "Most pending assessments", pass: "Most passes" };
const modeLink = computed(() => {
  const query = new URLSearchParams({ view:props.full ? "brief" : "full" });
  if (props.scope !== undefined) query.set("scope",props.scope);
  return hrefTo("overview?" + query);
});
const expand = defineModel<boolean>("inventory", {default:false});
const focus = computed(() => byRule(props.data, props.brief.lead.name, priority.value)[0]);
const links = {fail:"Inspect failures",pass:"See what passed",unknown:"Check for missing runs",vacuous:"Find pending reviews"};
const action = {
  fail: "Investigate", unknown: "Run", vacuous: "Assess", waived: "Review the exception for", pass: "Inspect",
};
function printBrief() { window.print(); }
</script>

<template>
  <section class="briefing" aria-label="Check outcomes">
    <div class="paper">{{ data.portal }} · Executive brief</div>
    <div class="strip">
      <h2>{{ category }} <span v-if="data.snapshot != null && !workspace()">· Snapshot #{{ data.snapshot }}</span></h2>
      <button type="button" class="sk-button" data-size="sm" @click="printBrief">Print brief / PDF</button>
    </div>
    <EditionLabel />
    <p v-if="data.editionNote">{{ data.editionNote }}</p>
    <p v-if="scope">{{ data.sources?.[scope]?.title ?? scope }}</p>
    <div class="spread">
      <div>
        <div class="verdict">
          <strong>{{ share(brief.sum.pass, brief.sum.total) }}%</strong>
          <div>Checks passed<small>{{ fmt(brief.sum.pass) }} of {{ fmt(brief.sum.total) }}</small></div>
        </div>
        <ScopeSummary :total="brief.sum.total" :counts="brief.sum" :states="brief.columns" :labels="labels"
          :link="k => mapHref({scope},undefined,k)" />
        <p>One result per rule and entity across {{ plural(brief.rows.length, 'scorecard') }}. Entities that a scorecard does not apply to are left out. <template v-if="brief.sum.unknown">“Not run” stays in the count because the check applies but its evidence is missing.</template></p>
        <p v-if="silent.length">{{ plural(silent.length, "scorecard") }} {{ silent.length === 1 ? "has" : "have" }} no results yet and {{ silent.length === 1 ? "is" : "are" }} not counted:
          <template v-for="(name, i) in silent.slice(0, 5)" :key="name">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(name))">{{ title(data, name) }}</a></template>{{ silent.length > 5 ? " and " + (silent.length - 5) + " more" : "" }}.</p>
      </div>
      <div class="priority">
        <template v-if="repo && reading()">
          <h3>Repository</h3>
          <p>Its level appears here once the sources have been read.</p>
        </template>
        <template v-else-if="repo">
          <h3>Repository · {{ repo.floor }}</h3>
          <p v-if="repo.next && !full"><a :href="modeLink">{{ nextCount }} of {{ repo.constituents.length }} scorecards of the repository at {{ repo.next }} or above →</a></p>
          <p v-if="repo.ladder.length">Levels, lowest first: {{ repo.ladder.join(", ") }}.</p>
          <p>The lowest of them sets the level.
            <template v-if="repo.next && capped.length">
              <a :href="hrefTo('scorecard/' + enc(capped[0].name))">{{ title(data,capped[0].name) }}</a>
              tops out at {{ repo.floor }}. Even a pass on every check here cannot unlock {{ repo.next }}.
            </template>
            <template v-else-if="repo.next">
              {{ plural(repo.holding.length,"scorecard") }} below {{ repo.next }}, including
              <a :href="hrefTo('scorecard/' + enc(repo.holding[0].name))">{{ title(data,repo.holding[0].name) }}</a>.
            </template>
          </p>
        </template>
        <h3 v-else>Where to start</h3>
        <p v-if="campaignLine"><a :href="hrefTo('campaigns')">{{ meta ? "Work campaigns" : "Active campaigns" }}</a> · {{ campaignLine }}</p>
        <p v-if="focus"><a class="investigate" :href="mapHref({scope}, brief.lead.name, priority, focus[0])">{{ action[priority] }} “{{ ruleTitle(brief.lead.name, focus[0]) }}” in {{ title(data, brief.lead.name) }} · {{ plural(focus[1].length, 'entity', 'entities') }} →</a></p>
      </div>
    </div>
    <div class="summary-highlights">
      <OutcomeHighlights :rows="brief.rows" :outcomes="featured" :labels="captions"
        :count="(row,k) => row.counts[k]" :total="row => row.counts.total"
        :title="row => title(data,row.name)" :href="(row,k) => mapHref({scope},row.name,k)"
        :detail="(_,k) => links[k]" />
    </div>
    <p>Largest counts by scorecard. Each fraction uses all its applicable checks. High volume can include low-severity findings.
      </p>
    <p v-if="meta">
      <a :href="hrefTo('meta')">How healthy are our standards? →</a>
      <template v-if="meta.total"> {{ fmt(meta.pass) }} of {{ fmt(meta.total) }} meta-standard checks passed.</template>
      <template v-else> No meta-standard checks recorded.</template>
      These checks rate the standards themselves and are counted separately.
    </p>
    <div class="paths">
      <a :href="mapHref({scope})">Explore check map →</a>
      <a :href="hrefTo('catalog')">Browse inventory</a>
      <a v-if="!data.sources && Object.values(data.entities ?? {}).some(item => item.relations?.out?.length)" :href="hrefTo('overview?view=network')">Trace relationships</a>
      <a v-if="!data.sources && !data.viewer" :href="hrefTo('overview?view=history')">Compare snapshots</a>
      <a v-if="data.readerEvidence" :href="hrefTo('overview?view=study')">Product &amp; design study · historical agent trial</a>
      <a v-if="meta" :href="hrefTo('scorecards?role=meta')">Meta-standards</a>
      <a v-if="Object.keys(data.tracks ?? {}).length" :href="hrefTo('tracks')">Tracks</a>
      <a v-if="!campaignLine && Object.keys(data.campaigns ?? {}).length" :href="hrefTo('campaigns')">Campaigns</a>
    </div>
    <div class="options">
      <a :href="modeLink">{{ full ? 'Back to the brief' : 'Full overview · levels, goals and inventory →' }}</a>
      <label><input v-model="expand" class="include-inventory" type="checkbox" /> Include inventory in print</label>
    </div>
    <div class="paper">
      <h3>Decision for this snapshot</h3>
      <p>Start with {{ title(data, brief.lead.name) }}. {{ action[priority] }} the rule “{{ ruleTitle(brief.lead.name, focus[0]) }}” for {{ plural(focus[1].length, 'entity', 'entities') }}. Open the check map in {{ data.portal }} to inspect the evidence.</p>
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
.strip,.paths,.verdict { display:flex; align-items:center; flex-wrap:wrap; gap:6px 16px; }
.strip { justify-content:space-between; }
.strip h2,.priority h3,.paper { font-size:14px; margin:0; }
.strip span,small,.briefing p { color:var(--muted); font-weight:400; font-size:14px; }
.spread { display:grid; grid-template-columns:1fr 1fr; gap:30px; margin:16px 0; }
.spread > div { min-width:0; }
.verdict { font-size:18px; font-weight:650; line-height:1.4; }
.verdict strong { font-size:clamp(48px,6vw,78px); letter-spacing:-.055em; line-height:1; }
small { display:block; }
.paths,.priority { font-size:14px; }
.priority { border-inline-start:1px solid var(--line); padding-inline-start:24px; }
.priority h3 { font-size:1.3rem; text-transform:none; letter-spacing:-.02em; color:var(--fg); line-height:1.2; }
.priority a,.options a { display:inline-block; min-height:24px; }
.priority .investigate { font-weight:650; }
.options { display:flex; gap:.5rem 1rem; align-items:baseline; justify-content:space-between; flex-wrap:wrap; color:var(--muted); font-size:.875rem; margin-top:.5rem; }
.options input { width:24px; height:24px; }
.options label { display:flex; gap:.4rem; align-items:center; min-height:26px; }
.paths { margin-top:.8rem; padding-top:10px; border-top:1px solid var(--line); }
.paths a { padding-block:5px; }
.paths a:first-child { font-weight:700; margin-inline-end:auto; }
.paper { display:none; }
@media screen and (max-width:860px) {
  .spread { grid-template-columns:100%; gap:12px; }
  .priority { padding:12px 0 0; border:0; border-top:1px solid var(--line); }
}
@media print {
  .strip button,.paths,.summary-highlights,.options { display:none; }
  .briefing { padding:0; border:0; print-color-adjust:exact; }
  .spread { grid-template-columns:100%; gap:16px; }
  .priority { padding:0; border:0; }
  .priority a.investigate { display:none; }
  .priority a,.briefing p a { color:inherit; text-decoration:none; }
  .paper { display:block; }
  .paper:first-child { font-size:25px; font-weight:700; margin-bottom:8px; }
  .paper h3 { margin:24px 0 6px; border-top:1px solid var(--line); padding-top:14px; }
}
</style>
