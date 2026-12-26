<script setup lang="ts">
/**
 * Inspect the scorecards and campaigns in a selected program.
 * @pageId track
 * @audience steward
 * @task inspect-track
 * @alternative tracks - The index compares programs.
 */
/** One track: its goal and next step, its scorecards (or a comparison's factors), its campaigns and the other tracks (`track`). */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import BothCounts from "../components/BothCounts.vue";
import LevelBadge from "../components/LevelBadge.vue";
import LevelLegend from "../components/LevelLegend.vue";
import NextMedal from "../components/NextMedal.vue";
import ProgressRing from "../components/ProgressRing.vue";
import RefLinks from "../components/RefLinks.vue";
import RichText from "../components/RichText.vue";
import RoleNote from "../components/RoleNote.vue";
import TallyRing from "../components/TallyRing.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import { nextMedal, ringMovers } from "../lib/campaigns";
import { enc } from "../lib/href";
import { capsRepo, isTop, tallyShort, title } from "../lib/rings";
import { hasBothRoles, trackRole } from "../lib/roles";
import { ringWhy, shortWhy } from "../lib/status";
import type { Summary } from "../lib/summary";
import { trackColor, trackStats, tracksSorted } from "../lib/tracks";
import { plural } from "../lib/words";
import type { ReportData } from "../types";
import CampaignCard from "./CampaignCard.vue";
import FactorCards from "./FactorCards.vue";
import ScorecardTable from "./ScorecardTable.vue";
import TrackStrip from "./TrackStrip.vue";

const props = defineProps<{ data: ReportData; summary: Summary; name: string }>();
const t = computed(() => trackStats(props.data, props.summary, props.name));
// TallyRing types its counts as a number record; the track's tally also carries the rule counts and both counting rules, which its words read.
type RingTally = Record<string, number> & { ahead: number; unknown: number };
const tally = computed(() => t.value.verdicts as unknown as RingTally);
const view = computed(() => {
  const D = props.data;
  const track = t.value;
  const def = track.def;
  const owner = def.owner ? def.owner.replace(/^group:/, "") : "";
  const weakest = track.cards[0] && track.cards[0].floor ? track.cards[0] : null;
  // The next step shows when there is a next medal or, on a portal with tracks, a verified step that moves the ring.
  const hasNext = !track.compare && (!!nextMedal(D, track.cards) || (Object.keys(D.tracks || {}).length > 0 && ringMovers(D, track.cards).some(m => !m.waits)));
  return {
    heading: def.title || props.name,
    sub: [owner ? "owned by " + owner : null, plural(track.rows.length, track.compare ? "factor" : "scorecard"), track.campaigns.length ? plural(track.campaigns.length, "campaign") : null].filter(Boolean).join(" · "),
    color: trackColor(track),
    goal: track.pct == null ? "Nothing is scored yet." : "On average " + track.pct + "% are there" + (track.none ? "; " + plural(track.none, "entity is", "entities are") + " still at none" + (track.noneRows > track.none ? ", on " + plural(track.noneRows, "scorecard row", "scorecard rows") : "") : "") + "." + (track.capped.length ? " " + ringWhy(D, track) + "." : "") + (track.short.length ? " " + shortWhy(D, track) + "." : ""),
    weakest,
    weakestTail: !weakest || !weakest.floor ? "" : capsRepo(D, weakest.row.name, weakest.floor) ? ", its only top level, so it caps the repository there until it gains a higher one." : isTop(D, weakest.row.name, weakest.floor) ? ", already its top level." : ".",
    hasNext,
    rows: track.cards.map(c => c.row),
    others: tracksSorted(D, props.summary).filter(o => o.name !== props.name),
  };
});
// The list that holds this track, on its own side.
const listHref = computed(() => hrefTo("tracks" + (hasBothRoles(props.data) && trackRole(props.data, props.name) === "meta" ? "?role=meta" : "")));
</script>

<template>
  <div>
    <section data-focus="">
      <nav class="crumb" aria-label="Breadcrumb"><a :href="listHref">Tracks</a>{{ " / " + view.heading }}</nav>
      <div class="ehead">
        <div><h2 tabindex="-1">{{ view.heading }}</h2><div class="sub">{{ view.sub }}</div></div>
        <TallyRing v-if="t.compare" :v="tally" :n="t.rows.length" :size="88" />
        <ProgressRing v-else :pct="t.pct" :size="88" :color="view.color" :label="t.pct == null ? 'not scored' : t.pct + '% at the top level'" />
      </div>
      <p v-if="t.def.description" class="lede" style="max-width:80ch"><RichText :text="t.def.description" /></p>
      <RefLinks :links="t.def.links" />
      <div v-if="t.compare"><p><b>{{ tallyShort(t.verdicts, t.rows.length).replace(/^a/, "A") + ". " }}</b><a :href="hrefTo('compare')">Open the comparison →</a></p><BothCounts :v="t.verdicts" :n="t.rows.length" /></div>
      <p v-else><b>{{ "Goal: every entity at the top level of each scorecard below. " }}</b>{{ view.goal }}<span v-if="view.weakest && view.weakest.floor">{{ " The weakest scorecard is " }}<a
        :href="hrefTo('scorecard/' + enc(view.weakest.row.name))">{{ title(data, view.weakest.row.name) }}</a>{{ ", at " }}<LevelBadge :level="view.weakest.floor" />{{ view.weakestTail }}</span></p>
      <div v-if="view.hasNext" style="max-width:80ch;margin-top:8px"><NextMedal :data="data" :cards="t.cards" /></div>
    </section>
    <section v-if="t.compare"><div class="head"><h2>Factors</h2></div><FactorCards :data="data" :names="t.rows.map(r => r.name)" /></section>
    <section v-else-if="t.rows.length">
      <div class="head"><h2>Scorecards</h2><span class="sub">Lowest level first</span></div>
      <RoleNote :roles="view.rows.map(r => scorecardRole(r.sc))" />
      <LevelLegend :data="data" :rows="view.rows" />
      <ScorecardTable :data="data" :rows="view.rows" floors />
    </section>
    <section v-if="t.campaigns.length">
      <div class="head"><h2>Campaigns on this track</h2><span class="sub">Time-bound pushes toward the goal</span></div>
      <div class="cards"><CampaignCard v-for="n in t.campaigns" :key="n" :data="data" :name="n" /></div>
    </section>
    <TrackStrip v-if="view.others.length" :data="data" :summary="summary" :shown="view.others" label="Other tracks" />
  </div>
</template>
