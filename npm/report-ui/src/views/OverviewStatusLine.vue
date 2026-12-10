<script setup lang="ts">
/**
 * One line under the language card: the status and the repository level that the overview's status
 * card explains further down, after the inventory, with a link to it. A reader sees where the work
 * stands without scrolling past every kind.
 */
import { computed } from "vue";
import LevelBadge from "../components/LevelBadge.vue";
import { campaignNamesSorted, healthVerdict, noFacts, type Summary } from "../lib/summary";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary }>();
const head = computed(() => {
  const v = healthVerdict(props.data, props.summary, campaignNamesSorted(props.data));
  const at = v.indexOf(": ");
  return at > 0 ? v.slice(0, at) : v;
});
const level = computed(() => props.summary.repo?.floor);
function toStatus(event: MouseEvent) {
  const card = (event.currentTarget as HTMLElement).closest(".seikika-report")?.querySelector<HTMLElement>('section.hero[aria-label="Status"]');
  if (!card) return;
  card.tabIndex = -1;
  card.scrollIntoView({ behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth", block: "start" });
  card.focus({ preventScroll: true });
}
</script>

<template>
  <p v-if="!noFacts(summary)" class="overview-status-line">
    <b>{{ "Status: " }}</b>{{ head }}<template v-if="level">{{ " · Repository level " }}<LevelBadge :level="level" /></template>
    {{ " " }}<button type="button" class="link" @click="toStatus">Where it stands ↓</button>
  </p>
</template>

<style scoped>
.overview-status-line {
  margin: 0 0 var(--space-4);
}

.overview-status-line .link {
  min-height: 24px;
}
</style>
