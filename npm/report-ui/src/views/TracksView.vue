<script setup lang="ts">
/** The tracks, lowest share at the top level first, then a comparison track and the scorecards on none; with a name, that track (`tracks`). */
import { computed } from "vue";
import LevelLegend from "../components/LevelLegend.vue";
import TrackKey from "../components/TrackKey.vue";
import type { Route } from "../lib/routes";
import type { Summary } from "../lib/summary";
import { furthestTrack, tracksSorted } from "../lib/tracks";
import type { ReportData } from "../types";
import ScorecardTable from "./ScorecardTable.vue";
import TrackCard from "./TrackCard.vue";
import TrackView from "./TrackView.vue";

const props = defineProps<{ data: ReportData; summary: Summary; route: Route }>();
const view = computed(() => {
  const all = tracksSorted(props.data, props.summary);
  return {
    all,
    furthest: furthestTrack(props.data, props.summary),
    plain: all.filter(t => !t.compare),
    rival: all.filter(t => t.compare),
    loose: props.summary.rows.filter(r => !r.sc.track || !(props.data.tracks || {})[r.sc.track]),
  };
});
</script>

<template>
  <TrackView v-if="route.name" :data="data" :summary="summary" :name="route.name" />
  <section v-else-if="!view.all.length"><div class="empty">This portal declares no tracks.</div></section>
  <div v-else>
    <section>
      <div class="head"><h2>Tracks</h2><span class="sub">Lowest share at the top level first</span></div>
      <p class="lede">A track is a long-running line of work: the scorecards that measure it and the campaigns that push on it. Its goal is every entity at the top level.</p>
      <TrackKey :tracks="view.all" />
      <div class="tracks"><TrackCard v-for="t in view.plain" :key="t.name" :data="data" :track="t" :flag="t.name === view.furthest ? 'Furthest from goal' : null" /></div>
    </section>
    <section v-if="view.rival.length">
      <div class="head"><h2>Measured against a rival</h2></div>
      <p class="lede">Its ring counts the factors where the product leads its rival, so it stands outside the order above.</p>
      <div class="tracks"><TrackCard v-for="t in view.rival" :key="t.name" :data="data" :track="t" :flag="t.name === view.furthest ? 'Furthest from goal' : null" /></div>
    </section>
    <section v-if="view.loose.length">
      <div class="head"><h2>Not on a track</h2></div>
      <LevelLegend :data="data" :rows="view.loose" />
      <ScorecardTable :data="data" :rows="view.loose" />
    </section>
  </div>
</template>
