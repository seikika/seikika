<script setup lang="ts">
/** Tracks as a row of small rings; `lead` drops the separator and names each standing (`trackStrip`). */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import ProgressRing from "../components/ProgressRing.vue";
import TallyRing from "../components/TallyRing.vue";
import { tallyShort, tallyWords } from "../lib/rings";
import { trackPath } from "../lib/routes";
import { ringWhy } from "../lib/status";
import type { Summary } from "../lib/summary";
import { furthestTrack, trackColor } from "../lib/tracks";
import type { ReportData } from "../types";

// eslint-disable-next-line @typescript-eslint/no-explicit-any -- track stats are untyped, as in lib/tracks
type Track = any;
const props = defineProps<{ data: ReportData; summary: Summary; shown: readonly Track[]; label: string; lead?: boolean }>();
const items = computed(() => {
  const furthest = furthestTrack(props.data, props.summary);
  return props.shown.map((o: Track) => {
    const standing = o.compare ? tallyWords(o.verdicts, o.rows.length) : o.pct == null ? "not scored" : o.pct + "% at the top level";
    const flag = Boolean(props.lead && o.name === furthest);
    return {
      o, standing, flag,
      href: hrefTo(trackPath(props.data, o.name)),
      title: standing + (o.capped && o.capped.length ? ". " + ringWhy(props.data, o) : ""),
      small: (o.compare ? tallyShort(o.verdicts, o.rows.length) : o.pct == null ? "not scored" : o.pct + "%") + (flag ? " · furthest from goal" : ""),
    };
  });
});
</script>

<template>
  <nav :class="'trackstrip' + (lead ? ' lead' : '')" :aria-label="label">
    <span v-if="!lead" class="sub">{{ label }}</span>
    <a v-for="item in items" :key="item.o.name" :href="item.href" :class="item.flag ? 'far' : undefined" :title="item.title">
      <TallyRing v-if="item.o.compare" :v="item.o.verdicts" :n="item.o.rows.length" :size="30" bare />
      <ProgressRing v-else :pct="item.o.pct" :size="30" :color="trackColor(item.o)" :label="item.standing" bare />
      <span><span>{{ item.o.def.title || item.o.name }}</span><small v-if="lead">{{ item.small }}</small><span v-else class="sr">{{ ": " + item.standing }}</span></span>
    </a>
  </nav>
</template>
