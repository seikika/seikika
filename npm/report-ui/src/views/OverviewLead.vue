<script setup lang="ts">
/** The overview's opening, for an executive: the verdict and the numbers (`overviewParts`, lead). The app draws the group standings after it. */
import { computed } from "vue";
import { campaignNamesSorted, type Summary } from "../lib/summary";
import type { ReportData } from "../types";
import OverviewHero from "./OverviewHero.vue";
import OverviewTiles from "./OverviewTiles.vue";

const props = defineProps<{ data: ReportData; summary: Summary }>();
const campaignNames = computed(() => campaignNamesSorted(props.data));
</script>

<template>
  <div>
    <OverviewHero :data="data" :summary="summary" :campaign-names="campaignNames" />
    <OverviewTiles :data="data" :summary="summary" :campaign-names="campaignNames" />
  </div>
</template>
