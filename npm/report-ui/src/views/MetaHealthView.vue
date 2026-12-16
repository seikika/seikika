<script setup lang="ts">
/**
 * Check the overall health of standards, reviews and assessment coverage.
 * @pageId meta
 * @audience author
 * @task understand-system
 * @alternative overview.standards - The definition review starts from individual failures.
 */
/**
 * Meta-standard health (`meta`): an opinionated dashboard of how well this install's own standards are
 * kept. A verdict first, then one tile per part of the portal's model (scorecards, meta-kinds,
 * assessments, rubrics, tracks and campaigns), then what to fix first and every meta item in one place.
 */
import { computed } from "vue";
import { briefing, labels, mapHref, pendingReviews } from "../lib/briefing";
import ScopeSummary from "./ScopeSummary.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import StatTile from "@seikika/ui/components/StatTile.vue";
import { kindRole, scorecardRole } from "@seikika/ui/standard-role";
import LevelBar from "../components/LevelBar.vue";
import LevelLegend from "../components/LevelLegend.vue";
import { assessmentIndex, rubricTitle } from "../lib/assessments";
import { kindParts } from "../lib/bars";
import { campaignStanding } from "../lib/campaigns";
import { enc } from "../lib/href";
import { kindTitle } from "../lib/kinds";
import { hrefTo } from "../lib/nav";
import { title } from "../lib/rings";
import { assessmentRole, campaignRole, idsOnSide, kindsById, rubricRole, trackRole } from "../lib/roles";
import { kindListPath, type Route } from "../lib/routes";
import { floorOf, LADDER } from "../lib/rules";
import { campaignNamesSorted, type Summary } from "../lib/summary";
import { tracksSorted } from "../lib/tracks";
import { fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";
import CampaignCard from "./CampaignCard.vue";
import ScorecardTable from "./ScorecardTable.vue";
import TrackCard from "./TrackCard.vue";

const props = defineProps<{ data: CatalogReport; summary: Summary; route: Route }>();
const D = computed(() => props.data);

const health = computed(() => {
  const data = D.value;
  const S = props.summary;
  // Meta-scorecards, weakest first: the summary already orders by entities at none, then bronze.
  const rows = S.rows.filter(r => !r.compare && scorecardRole(r.sc) === "meta");
  const scoredRows = rows.filter(r => r.scored);
  const atTop = scoredRows.filter(r => r.topShare === 100);
  const floors = rows.map(r => ({ r, floor: floorOf(data, r.name) })).filter(x => x.floor);
  floors.sort((a, b) => LADDER.indexOf(a.floor as string) - LADDER.indexOf(b.floor as string) || (a.r.topShare || 0) - (b.r.topShare || 0));
  const weakest = floors[0] ?? null;
  const share = scoredRows.length ? Math.round(scoredRows.reduce((n, r) => n + r.topShare, 0) / scoredRows.length) : null;
  const checks = briefing(rows);
  const {pending:notAssessed, skipped} = pendingReviews(data, rows);
  const pendingDetail = "Each item counts once per scorecard awaiting judgment."
    + (skipped ? " Excludes " + plural(skipped,"skipped item") + "." : "");

  const kinds = Object.keys(data.catalog || {}).filter(k => kindRole(k, data.kinds) === "meta" && idsOnSide(data, k, "meta").length)
    .map(k => {
      const ids = idsOnSide(data, k, "meta");
      const parts = kindParts(S, ids);
      const scored = ids.filter(id => S.worst[id]).length;
      return { k, n: ids.length, scored, parts: scored ? parts : [], href: hrefTo(kindListPath(k, "meta", data.kinds)) };
    })
    .sort((a, b) => b.n - a.n);
  const kindEntities = kinds.reduce((n, k) => n + k.n, 0);
  const kindScored = kinds.reduce((n, k) => n + k.scored, 0);

  const kinds_ = kindsById(data);
  const runs = assessmentIndex(data).runs.filter(run => assessmentRole(data, run, kinds_) === "meta");
  const failing = runs.filter(run => run.verdict === "fail").length;
  // Review state is published with each run's fields; older snapshots have none, and say nothing here.
  const reviewKnown = runs.some(run => run.reviewState || run.reviewVerdict);
  const unreviewed = runs.filter(run => !run.isReview && (run.reviewState === "missing" || run.reviewState === "stale" || run.sameAssessor)).length;
  const rubrics = Object.entries(data.rubrics || {}).filter(([, r]) => rubricRole(r, data.kinds) === "meta")
    .map(([id, r]) => ({ id, title: rubricTitle(r.name), kind: kindTitle(data, r.kind), runs: runs.filter(run => run.rubricId === id).length }));

  const tracks = tracksSorted(data, S).filter(t => trackRole(data, t.name) === "meta");
  const campaigns = campaignNamesSorted(data).filter(n => campaignRole(data, n) === "meta");
  const onTarget = campaigns.filter(n => campaignStanding(data, (data.campaigns || {})[n]) === "on").length;

  const verdict = !rows.length ? "This portal declares no meta-standards, so nothing rates its own standards yet."
    : !scoredRows.length ? "No meta-standard has scored anything yet."
      : atTop.length === scoredRows.length ? "All rated items are at their highest level. Review outstanding evidence before relying on those levels."
        : fmt(atTop.length) + " of " + plural(scoredRows.length, "meta-standard") + " " + (atTop.length === 1 ? "has" : "have") + " every item at the top level; on average " + share + "% of items are."
          + (weakest ? " The weakest is " + title(data, weakest.r.name) + ", at " + weakest.floor + "." : "");
  return {
    rows, checks, scoredRows, atTop, weakest, share, notAssessed, pendingDetail, kinds, kindEntities, kindScored,
    runs, failing, unreviewed, reviewKnown, rubrics, tracks, campaigns, onTarget, verdict,
    attention: floors.map(({r}) => r).filter(r => r.scored && r.topShare < 100).slice(0, 5),
  };
});
</script>

<template>
  <div class="meta-health">
    <section class="sk-meta-surface" data-focus="">
      <div class="head"><h2 tabindex="-1"><RoleMark role="meta" />Health</h2><span class="sub">How well this install keeps its own standards</span></div>
      <a :href="hrefTo('overview?view=standards')">Find a rule or scorecard and inspect its quality →</a>
      <p class="lede">Meta-standards rate the portal's standards and model, not the work: whether each rule, scorecard, kind and field is tested, explained and decided, and whether judged rules have current, independent assessments. Gold here means well-formed, not that the work passed.</p>
      <template v-if="health.checks.sum.total">
        <p><b>{{ fmt(health.checks.sum.pass) }} of {{ fmt(health.checks.sum.total) }} meta-standard checks passed</b></p>
        <ScopeSummary :total="health.checks.sum.total" :states="health.checks.columns" :labels="labels" :counts="health.checks.sum"
          :link="k => mapHref({role:'meta',scope:route.query?.scope},undefined,k)" />
      </template>
      <p class="health-verdict"><b>{{ health.verdict }}</b></p>
      <div class="health-tiles">
        <StatTile label="Meta-scorecards at the top level" :value="health.scoredRows.length ? fmt(health.atTop.length) + ' of ' + fmt(health.scoredRows.length) : '—'"
          :detail="health.share == null ? 'None has scored an item yet.' : 'On average ' + health.share + '% of rated items are at the top level.'"
          :tone="health.scoredRows.length && health.atTop.length === health.scoredRows.length ? 'success' : health.weakest?.floor === 'none' ? 'danger' : 'neutral'" :href="hrefTo('scorecards?role=meta')" />
        <StatTile label="Meta-catalog" :value="fmt(health.kindEntities)" :detail="plural(health.kinds.length, 'kind') + '; ' + fmt(health.kindScored) + ' of the entities are rated by a meta-standard.'" :href="hrefTo('catalog?role=meta')" />
        <StatTile label="Items awaiting assessment" :value="fmt(health.notAssessed)" :tone="health.notAssessed ? 'warning' : 'success'"
          :detail="health.pendingDetail" :href="hrefTo('scorecards?role=meta')" />
        <StatTile label="Meta-standard assessments" :value="fmt(health.runs.length)" :tone="health.failing ? 'danger' : 'neutral'"
          :detail="(health.failing ? plural(health.failing, 'run fails', 'runs fail') : 'No run fails') + (!health.reviewKnown ? '.' : health.unreviewed ? '; ' + plural(health.unreviewed, 'run lacks', 'runs lack') + ' a current independent review.' : '; every run has a current independent review.')" :href="hrefTo('assessments?role=meta')" />
        <StatTile v-if="health.campaigns.length" label="Meta-standard campaigns on target" :value="fmt(health.onTarget) + ' of ' + fmt(health.campaigns.length)"
          :tone="health.onTarget === health.campaigns.length ? 'success' : 'neutral'" detail="Time-boxed pushes on the standards themselves." :href="hrefTo('campaigns?role=meta')" />
        <StatTile v-if="health.rubrics.length" label="Meta-standard rubrics" :value="fmt(health.rubrics.length)" :detail="'What agents judge rules and scorecards against.'" :href="hrefTo('rubrics?role=meta')" />
      </div>
    </section>

    <section v-if="health.attention.length">
      <div class="head"><h2>Fix first</h2><a :href="hrefTo('scorecards?role=meta')">{{ "All " + plural(health.rows.length, "meta-scorecard") + " →" }}</a></div>
      <p class="lede">Lowest level first. Ties show the smaller share at the top level first.</p>
      <LevelLegend :data="data" :rows="health.attention" />
      <ScorecardTable :data="data" :rows="health.attention" floors />
    </section>
    <section v-else-if="health.scoredRows.length"><p class="empty good">✓ Every meta-standard that has scored is at its top level.</p></section>

    <section v-if="health.kinds.length">
      <div class="head"><h2>Meta-kinds</h2><a :href="hrefTo('catalog?role=meta')">Meta-catalog →</a></div>
      <p class="lede">The parts of the portal's own model, each with its items at their weakest level.</p>
      <div class="kinds">
        <a v-for="k in health.kinds" :key="k.k" :href="k.href" class="kind sk-meta-surface">
          <strong>{{ kindTitle(data, k.k) }}</strong>
          <span>{{ plural(k.n, "entity", "entities") + (k.scored < k.n ? " · " + fmt(k.n - k.scored) + " not scored" : "") }}</span>
          <LevelBar v-if="k.parts.length" :parts="k.parts" cls="xs" />
        </a>
      </div>
    </section>

    <section v-if="health.tracks.length">
      <div class="head"><h2>Meta-standard tracks</h2><a :href="hrefTo('tracks?role=meta')">All →</a></div>
      <div class="tracks"><TrackCard v-for="t in health.tracks" :key="t.name" :data="data" :track="t" /></div>
    </section>

    <section v-if="health.campaigns.length">
      <div class="head"><h2>Meta-standard campaigns</h2><a :href="hrefTo('campaigns?role=meta')">All →</a></div>
      <div class="cards campaign-cards"><CampaignCard v-for="n in health.campaigns" :key="n" :data="data" :name="n" detailed /></div>
    </section>

    <section v-if="health.rubrics.length">
      <div class="head"><h2>Meta-standard rubrics</h2><a :href="hrefTo('rubrics?role=meta')">All →</a></div>
      <div class="cards">
        <a v-for="r in health.rubrics" :key="r.id" :href="hrefTo('rubric/' + enc(r.id))" class="card sk-meta-surface"><div><div class="t">{{ r.title }}</div><div class="s">{{ "Judges " + r.kind + " · " + plural(r.runs, "run") }}</div></div></a>
      </div>
    </section>
  </div>
</template>
