<script setup lang="ts">
/**
 * Find improvement goals that are behind schedule.
 * @pageId campaigns
 * @audience steward
 * @task prioritize-improvements
 * @alternative tracks - Tracks group standards by purpose.
 */
/**
 * Every campaign of one side of the report, as cards or a grid, behind target first, with a search and
 * a standing filter (`campaigns`, `campaigns?role=meta`). One campaign is `campaign/<name>`.
 */
import { computed, ref, watch } from "vue";
import CollectionView from "@seikika/ui/components/CollectionView.vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import { CAMPAIGN_COLUMNS, campaignRows } from "../lib/collection-grids";
import { campaignStanding } from "../lib/campaigns";
import { useListLayout, useListQuery } from "../lib/list-layout";
import { matches } from "../lib/list-filter";
import { currentRoute, hrefTo, replaceRoute } from "../lib/nav";
import { campaignRole, hasBothRoles, listSide, sideOf } from "../lib/roles";
import type { Route } from "../lib/routes";
import { campaignNamesSorted, type Summary } from "../lib/summary";
import { trackTitle } from "../lib/tracks";
import { plural } from "../lib/words";
import type { ReportData } from "../types";
import CampaignCard from "./CampaignCard.vue";

const props = defineProps<{ data: ReportData; summary: Summary; route: Route }>();
const split = computed(() => hasBothRoles(props.data));
const side = computed(() => listSide(props.route));
const meta = computed(() => split.value && side.value === "meta");
const layout = useListLayout(() => props.route, "campaigns");
const query = useListQuery(() => props.route);
const standing = ref("");
const STANDINGS = [["", "Any standing"], ["off", "Behind target"], ["on", "On target"], ["empty", "Not scored yet"]] as const;

watch(() => [props.route.query?.role, props.route.query?.filter], () => {
  standing.value = STANDINGS.find(([value]) => value === props.route.query?.filter)?.[0] ?? "";
}, { immediate: true });
watch([query, standing], ([text, status]) => {
  const [path, search] = currentRoute().slice(1).split("?", 2);
  if (path !== "campaigns") return;
  const params = new URLSearchParams(search);
  if (text) params.set("q", text); else params.delete("q");
  if (status) params.set("filter", status); else params.delete("filter");
  replaceRoute(path + (params.size ? "?" + params : ""));
});

const view = computed(() => {
  const D = props.data;
  const every = campaignNamesSorted(D);
  const all = every.filter(n => !split.value || sideOf(campaignRole(D, n)) === side.value);
  const shown = all.filter(n => {
    const c = (D.campaigns || {})[n];
    return matches(query.value, c.title || n, c.description, c.track ? trackTitle(D, c.track) : "", c.owner)
      && (!standing.value || campaignStanding(D, c) === standing.value);
  });
  return { all, shown, other: every.length - all.length, rows: campaignRows(D, shown) };
});
const otherLink = computed(() => meta.value ? "campaigns" : "campaigns?role=meta");
</script>

<template>
  <section>
    <div class="head"><h2>{{ meta ? "Meta-standard campaigns" : "Campaigns" }}</h2><span class="sub">Behind target first</span></div>
    <p class="lede">A campaign is a time-boxed push: a goal on some scorecards, a target share of entities meeting it, and a date.<template v-if="view.other">{{ " " }}<a :href="hrefTo(otherLink)">{{ plural(view.other, meta ? "campaign pushes" : "meta-standard campaign pushes", meta ? "campaigns push" : "meta-standard campaigns push") + (meta ? " on the work →" : " on the standards themselves →") }}</a></template></p>
    <div v-if="!view.all.length" class="empty">{{ meta ? "No campaign includes only meta-standards." : view.other ? "Every campaign here pushes on the standards themselves; none on the work." : "No campaigns in this portal." }}</div>
    <CollectionView v-else v-model:layout="layout" v-model:query="query" noun="campaigns" :shown="view.shown.length" :total="view.all.length" search-label="Search campaigns">
      <template #filters>
        <label class="collection-filter"><span class="sr">Standing</span><select v-model="standing" aria-label="Standing"><option v-for="[value, text] in STANDINGS" :key="value" :value="value">{{ text }}</option></select></label>
      </template>
      <template #cards>
        <div class="cards campaign-cards"><CampaignCard v-for="n in view.shown" :key="n" :data="data" :name="n" detailed /></div>
      </template>
      <template #grid>
        <DataGrid :columns="CAMPAIGN_COLUMNS" :rows="view.rows" :row-key="row => row.name" :caption="plural(view.rows.length, 'campaign')" leaf-noun="campaigns" height="none" />
      </template>
    </CollectionView>
  </section>
</template>
