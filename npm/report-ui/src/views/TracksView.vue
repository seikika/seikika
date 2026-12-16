<script setup lang="ts">
/**
 * Choose a program of standards to investigate.
 * @pageId tracks
 * @audience steward
 * @task browse-tracks
 * @alternative campaigns - Campaigns describe time-bound improvements.
 */
/**
 * The tracks of one side of the report, as cards or a grid: lowest share at the top level first, then
 * comparison tracks and the scorecards on none. With a name, that track (`tracks`, `tracks?role=meta`).
 */
import { computed } from "vue";
import CollectionView from "@seikika/ui/components/CollectionView.vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import LevelLegend from "../components/LevelLegend.vue";
import TrackKey from "../components/TrackKey.vue";
import { TRACK_COLUMNS, trackRows } from "../lib/collection-grids";
import { useListLayout, useListQuery } from "../lib/list-layout";
import { matches } from "../lib/list-filter";
import { hrefTo } from "../lib/nav";
import { hasBothRoles, listSide, sideOf, trackRole } from "../lib/roles";
import type { Route } from "../lib/routes";
import type { Summary } from "../lib/summary";
import { furthestTrack, tracksSorted } from "../lib/tracks";
import { plural } from "../lib/words";
import type { ReportData } from "../types";
import ScorecardTable from "./ScorecardTable.vue";
import TrackCard from "./TrackCard.vue";
import TrackView from "./TrackView.vue";

const props = defineProps<{ data: ReportData; summary: Summary; route: Route }>();
const split = computed(() => hasBothRoles(props.data));
const side = computed(() => listSide(props.route));
const onSide = (role: ReturnType<typeof trackRole>) => !split.value || sideOf(role) === side.value;
const query = useListQuery(() => props.route);
const layout = useListLayout(() => props.route, "tracks");
const view = computed(() => {
  const every = tracksSorted(props.data, props.summary);
  const all = every.filter(t => onSide(trackRole(props.data, t.name)));
  const shown = all.filter(t => matches(query.value, t.def.title || t.name, t.def.description));
  return {
    all, shown,
    other: every.length - all.length,
    furthest: furthestTrack(props.data, props.summary),
    plain: shown.filter(t => !t.compare),
    rival: shown.filter(t => t.compare),
    rows: trackRows(props.data, shown),
    loose: props.summary.rows.filter(r => (!r.sc.track || !(props.data.tracks || {})[r.sc.track]) && onSide(scorecardRole(r.sc))),
  };
});
const meta = computed(() => split.value && side.value === "meta");
const otherLink = computed(() => meta.value ? "tracks" : "tracks?role=meta");
</script>

<template>
  <TrackView v-if="route.name" :data="data" :summary="summary" :name="route.name" />
  <div v-else>
    <section>
      <div class="head"><h2>{{ meta ? "Meta-standard tracks" : "Tracks" }}</h2><span v-if="view.all.length" class="sub">Lowest share at the top level first</span></div>
      <p class="lede">A track is a long-running line of work: the scorecards that measure it and the campaigns that push on it. Its goal is every entity at the top level.<template v-if="view.other">{{ " " }}<a :href="hrefTo(otherLink)">{{ plural(view.other, meta ? "track rates" : "meta-standard track rates", meta ? "tracks rate" : "meta-standard tracks rate") + (meta ? " the work →" : " the standards themselves →") }}</a></template></p>
      <div v-if="!view.all.length" class="empty">{{ meta ? "No track holds only meta-standards." : view.other ? "Every track here rates the standards themselves; none rates the work." : "This portal declares no tracks." }}</div>
      <CollectionView v-else v-model:layout="layout" v-model:query="query" noun="tracks" :shown="view.shown.length" :total="view.all.length" search-label="Search tracks">
        <template #cards>
          <TrackKey :tracks="view.shown" />
          <div class="tracks"><TrackCard v-for="t in view.plain" :key="t.name" :data="data" :track="t" :flag="t.name === view.furthest ? 'Furthest from goal' : null" /></div>
          <template v-if="view.rival.length">
            <h3>Measured against a rival</h3>
            <p class="lede">Its ring counts the factors where the product leads its rival, so it stands outside the order above.</p>
            <div class="tracks"><TrackCard v-for="t in view.rival" :key="t.name" :data="data" :track="t" :flag="t.name === view.furthest ? 'Furthest from goal' : null" /></div>
          </template>
        </template>
        <template #grid>
          <DataGrid :columns="TRACK_COLUMNS" :rows="view.rows" :row-key="row => row.name" :caption="plural(view.rows.length, 'track')" leaf-noun="tracks" height="none" />
        </template>
      </CollectionView>
    </section>
    <section v-if="view.loose.length">
      <div class="head"><h2>Not on a track</h2></div>
      <LevelLegend :data="data" :rows="view.loose" />
      <ScorecardTable :data="data" :rows="view.loose" />
    </section>
  </div>
</template>
