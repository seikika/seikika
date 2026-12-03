<script setup lang="ts">
/**
 * One row per factor: the share of its rules behind grows left of the axis, ahead grows right; parity is
 * the gap (`headToHead`).
 */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import { enc } from "../lib/href";
import { title } from "../lib/rings";
import { STANDING_MARK } from "../lib/tracks";
import type { Comparison, ReportData } from "../types";

const props = defineProps<{ data: ReportData; all: Record<string, Comparison>; names: readonly string[]; peer: string; current?: string }>();

const rows = computed(() => props.names
  .map(n => {
    const c = { ahead: 0, parity: 0, behind: 0, total: 0 };
    for (const r of Object.keys(props.all[n].rules || {})) {
      const v = (props.all[n].rules[r] || {})[props.peer] || "unknown";
      if (v in c) c[v as "ahead" | "parity" | "behind"]++;
      c.total++;
    }
    return { n, c };
  })
  .sort((a, b) => b.c.behind / Math.max(1, b.c.total) - a.c.behind / Math.max(1, a.c.total) || a.c.ahead / Math.max(1, a.c.total) - b.c.ahead / Math.max(1, b.c.total))
  .map(({ n, c }) => {
    const pct = (k: "ahead" | "behind") => Math.round((100 * c[k]) / Math.max(1, c.total));
    const name = title(props.data, n);
    return {
      n, c, name,
      behind: pct("behind"),
      ahead: pct("ahead"),
      label: name + ": " + c.behind + " behind, " + c.parity + " at parity, " + c.ahead + " ahead, of " + c.total + " rules",
      tip: c.behind + " behind · " + c.parity + " at parity · " + c.ahead + " ahead, of " + c.total + " rules",
    };
  }));
const measured = computed(() => rows.value.some(r => r.c.ahead || r.c.behind || r.c.parity));
</script>

<template>
  <p v-if="!measured" class="empty">Not measured yet. No factor has a value, so there is no ahead, parity, or behind to chart.</p>
  <div v-else class="h2h">
    <div class="h2h-head" aria-hidden="true"><span></span><span class="behind">{{ STANDING_MARK.behind + " behind" }}</span><span class="ahead">{{ "ahead " + STANDING_MARK.ahead }}</span></div>
    <a v-for="r in rows" :key="r.n" :href="hrefTo('compare/' + enc(r.n))" class="h2h-row" :aria-label="r.label" :title="r.tip" :aria-current="r.n === current ? 'true' : undefined"><span class="h2h-name">{{ r.name }}</span><span class="h2h-l"><span :style="'width:' + r.behind + '%'"></span></span><span class="h2h-r"><span :style="'width:' + r.ahead + '%'"></span></span></a>
    <div class="h2h-foot">Share of each factor's rules; the gap is parity</div>
  </div>
</template>
