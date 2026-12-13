<script setup lang="ts">
/**
 * The overview after the group standings: standard decisions, campaigns and tracks, then the work an
 * owner acts on, and last the meta-standards an operator maintains and what is in the box (`overviewParts`, rest).
 */
import { hrefTo } from "../lib/nav";
import { computed, nextTick, ref } from "vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import LevelLegend from "../components/LevelLegend.vue";
import RoleNote from "../components/RoleNote.vue";
import { splitUnassessed } from "../lib/bars";
import { enc } from "../lib/href";
import { kindDescription, kindGroupsOf, kindTitle } from "../lib/kinds";
import { hasBothRoles, sideReport } from "../lib/roles";
import { campaignNamesSorted, noFacts, share, summarize, type Row, type Summary } from "../lib/summary";
import { furthestTrack, trackTitle, tracksSorted } from "../lib/tracks";
import { fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";
import CampaignCard from "./CampaignCard.vue";
import OverviewClearLine from "./OverviewClearLine.vue";
import ScorecardTable from "./ScorecardTable.vue";
import TrackStrip from "./TrackStrip.vue";

const props = defineProps<{ data: CatalogReport; summary: Summary }>();

const decisions = computed(() => {
  const summary = props.data.rebellionSummary;
  if (summary?.format !== "seikika-rebellion-summary/v1" || !Array.isArray(summary.standards)) return null;
  const { activeRejections, observedAssignments, unknownAssignments, missingSources, legacySources, staleSources } = summary;
  if (!observedAssignments && !unknownAssignments && !staleSources) return null;
  return {
    lead: `${activeRejections} active rejections across ${observedAssignments} observed assignments.`,
    gaps: unknownAssignments || missingSources || legacySources || staleSources
      ? `Coverage gaps include ${unknownAssignments} unresolved assignments, ${missingSources} missing sources, ${legacySources} sources without decision reports and ${staleSources} stale publications.`
      : null,
    standards: summary.standards.length
      ? summary.standards.filter(row => row && typeof row.standard === "string")
        .map(row => `${row.issuer} / ${row.standard} @ ${row.revision} — ${row.activeRejections} rejected among ${row.observedAssignments} observed assignments; ${row.unknownAssignments} unresolved.`)
      : null,
  };
});

const campaignNames = computed(() => campaignNamesSorted(props.data));

// The meta-standards' own progress, counted like the work's at the top of the overview: their
// entities at the top level of every meta-standard that rates them, and their checks passing.
const metaProgress = computed(() => {
  if (!hasBothRoles(props.data)) return null;
  const S = summarize(sideReport(props.data, "meta"));
  const scored = Object.keys(S.worst).length;
  const c = S.checks;
  const checks = c.pass + c.vacuous + c.fail + c.unknown;
  if (!scored) return null;
  return { scored, top: S.atTop.length, checks, pct: share(c.pass, checks) };
});

// What's in the box lists the work's kinds; the model's kinds are counted in one link to the meta-catalog.
const box = computed(() => {
  const D = props.data;
  if (!hasBothRoles(D)) return { data: D, metaKinds: 0, metaEntities: 0 };
  const work = sideReport(D, "standard");
  const meta = sideReport(D, "meta").catalog;
  return { data: work, metaKinds: Object.keys(meta).length, metaEntities: Object.values(meta).reduce((n, ids) => n + ids.length, 0) };
});
const boxCount = computed(() => Object.values(box.value.data.catalog || {}).reduce((n, ids) => n + ids.length, 0));

const tracks = computed(() => {
  const D = props.data;
  const S = props.summary;
  const sorted = tracksSorted(D, S);
  const far = furthestTrack(D, S);
  return {
    sorted,
    lede: (far ? plural(sorted.length, "long-running line") + " of work. " + trackTitle(D, far) + " has the lowest share of entities at the top level. " : "") +
      "Each ring is its scorecards' average share of entities at the top level." +
      (sorted.some(t => t.compare) ? " The comparison track's ring counts factors ahead of a rival instead." : "") + " Open a track for its scorecards and campaigns.",
  };
});

const rows = computed(() => {
  const D = props.data;
  const isMeta = (r: Row) => scorecardRole(r.sc) === "meta";
  const workRows = props.summary.rows.filter(r => !isMeta(r));
  const metaRows = props.summary.rows.filter(r => isMeta(r) && !r.compare);
  const attention = workRows.filter(r => r.none > 0 && !r.compare);
  const clear = workRows.filter(r => r.none === 0 && !r.compare && r.scored);
  const unscored = workRows.filter(r => !r.compare && !r.scored);
  const clearHollow = clear.filter(r => splitUnassessed(D, r.name, r.parts).some(p => p.hollow));
  const clearBelow = clear.filter(r => clearHollow.indexOf(r) < 0 && r.topShare < 100);
  return {
    workRows, metaRows, attention, clear, unscored, clearHollow, clearBelow,
    accounted: attention.length + clear.length + unscored.length,
    clean: clear.length - clearHollow.length,
    attFold: attention.length > 4 ? 3 : attention.length,
    metaAttention: metaRows.filter(r => r.none > 0),
    roles: workRows.filter(r => !r.compare).map(r => scorecardRole(r.sc)),
  };
});

const showAll = ref(false);
const clearWrap = ref<HTMLElement>();
async function toggleClear(open: boolean) {
  showAll.value = open;
  await nextTick();
  clearWrap.value?.querySelector("button")?.focus();
}

const attOpen = ref(false);
const attTable = ref<{ $el: HTMLElement }>();
async function toggleAttention() {
  attOpen.value = !attOpen.value;
  if (!attOpen.value) return;
  await nextTick();
  attTable.value?.$el.querySelectorAll<HTMLElement>("a.row")[rows.value.attFold]?.focus();
}
</script>

<template>
  <div>
    <section v-if="decisions">
      <h2>Standard decisions</h2>
      <p>{{ decisions.lead }}</p>
      <p v-if="decisions.gaps" class="sub">{{ decisions.gaps }}</p>
      <details v-if="decisions.standards">
        <summary>Decisions by standard</summary>
        <ul><li v-for="(text, i) in decisions.standards" :key="i">{{ text }}</li></ul>
      </details>
    </section>
    <section v-if="campaignNames.length">
      <div class="head"><h2>Campaigns</h2><span class="sub">{{ hasBothRoles(data) ? "Work and meta-standards · " : "" }}Goals behind target first</span></div>
      <div class="cards"><CampaignCard v-for="n in campaignNames" :key="n" :data="data" :name="n" /></div>
    </section>
    <section v-if="tracks.sorted.length">
      <div class="head"><h2>Tracks</h2><a :href="hrefTo('tracks')">{{ hasBothRoles(data) ? "Work tracks" : "All tracks" }} →</a>
        <a v-if="hasBothRoles(data)" :href="hrefTo('tracks?role=meta')">Meta-standard tracks →</a></div>
      <p class="lede">{{ tracks.lede }}</p>
      <TrackStrip :data="data" :summary="summary" :shown="tracks.sorted" label="Tracks" lead />
    </section>
    <section>
      <div class="head">
        <h2 id="need-att"><template v-if="rows.metaRows.length"><RoleMark role="standard" />{{ " " }}</template>{{ rows.attention.length ? (rows.metaRows.length ? "Standards that need attention" : "Scorecards that need attention") : rows.metaRows.length ? "Standards" : "Scorecards" }}</h2>
        <span v-if="rows.attention.length" class="sub">Most entities at none first</span>
      </div>
      <p class="lede">{{ noFacts(summary) ? "No entity has a level yet, so these scorecards have nothing to show." : "Each scorecard rates every entity of one kind against levels of rules. An entity is at none until it passes every rule of the first level." }}</p>
      <RoleNote v-if="!rows.metaRows.length" :roles="rows.roles" />
      <LevelLegend v-if="rows.unscored.length !== rows.workRows.length" :data="data" :rows="rows.workRows" />
      <ScorecardTable v-if="rows.attention.length" ref="attTable" :data="data" :rows="attOpen ? rows.attention : rows.attention.slice(0, rows.attFold)" />
      <div v-if="rows.attention.length > rows.attFold" class="more"><button class="link" :aria-expanded="attOpen ? 'true' : 'false'" @click="toggleAttention">{{ attOpen ? "Show only the first " + rows.attFold : "Show the other " + fmt(rows.attention.length - rows.attFold) + " that need attention" }}</button></div>
      <div v-if="rows.clear.length" ref="clearWrap">
        <div v-if="showAll">
          <p class="empty good"><OverviewClearLine :data="data" :attention="rows.attention.length" :accounted="rows.accounted" :clean="rows.clean" :below="rows.clearBelow" :hollow="rows.clearHollow" :unscored="rows.unscored.length" /><button
            class="link" aria-expanded="true" @click="toggleClear(false)">Hide them</button></p>
          <ScorecardTable :data="data" :rows="rows.clear" />
        </div>
        <p v-else class="empty good"><OverviewClearLine :data="data" :attention="rows.attention.length" :accounted="rows.accounted" :clean="rows.clean" :below="rows.clearBelow" :hollow="rows.clearHollow" :unscored="rows.unscored.length" /><button
          class="link" aria-expanded="false" @click="toggleClear(true)">Show them</button></p>
      </div>
      <div v-if="rows.unscored.length"><p class="empty">{{ plural(rows.unscored.length, "scorecard has", "scorecards have") + " no scored entity yet:" }}</p><ScorecardTable :data="data" :rows="rows.unscored" /></div>
    </section>
    <section v-if="rows.metaRows.length" class="meta-standards">
      <div class="head"><h2 id="meta-att"><RoleMark role="meta" />{{ " Meta-standards" }}</h2><a :href="hrefTo('meta')">Meta-standard health →</a></div>
      <p class="lede">These rate the standards themselves: whether each rule, scorecard and field is tested, explained and decided. Portal operators act on them. A low level here means a standard may score work wrongly, not that the work failed.</p>
      <p v-if="metaProgress" class="meta-progress"><strong>{{ fmt(metaProgress.top) }}</strong>{{ " of " + plural(metaProgress.scored, "rated part", "rated parts") + " of the portal's model " + (metaProgress.top === 1 ? "is" : "are") + " at the top level of every meta-standard that rates " + (metaProgress.top === 1 ? "it" : "them") }}<template v-if="metaProgress.checks">{{ " · " + metaProgress.pct + "% of " + fmt(metaProgress.checks) + " meta checks pass" }}</template>.</p>
      <ScorecardTable v-if="rows.metaAttention.length" :data="data" :rows="rows.metaAttention.slice(0, 3)" />
      <p v-else class="empty good">No meta-standard has a rule, scorecard or field at the none level.</p>
      <p v-if="rows.metaAttention.length > 3" class="more"><a :href="hrefTo('scorecards?role=meta')">{{ "See the other " + fmt(rows.metaAttention.length - 3) + " meta-standards that need attention →" }}</a></p>
    </section>
    <section v-if="boxCount || box.metaKinds">
      <div class="head"><h2>What's in the box</h2><a :href="hrefTo('catalog')">Browse the catalog →</a></div>
      <div v-for="(g, i) in kindGroupsOf(box.data)" :key="i" class="boxrow">
        <div class="bg">{{ g.title }}<small>{{ plural(g.count, "entity", "entities") }}</small></div>
        <div class="box"><a v-for="k in g.kinds" :key="k" :href="hrefTo('catalog/' + enc(k))" :title="kindDescription(data, k) ? kindDescription(data, k).replace(/`/g, '') : undefined">{{ kindTitle(data, k) }}<b>{{ fmt((box.data.catalog || {})[k].length) }}</b></a></div>
      </div>
      <p v-if="box.metaKinds" class="more"><a :href="hrefTo('catalog?role=meta')">{{ "The portal's own model, " + plural(box.metaEntities, "entity", "entities") + " in " + plural(box.metaKinds, "kind") + ", is in the meta-catalog →" }}</a></p>
    </section>
  </div>
</template>
