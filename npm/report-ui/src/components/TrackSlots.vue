<script setup lang="ts">
/**
 * One bar per scored scorecard on a track, its share at the top level, with their average dashed
 * (`trackSlots`). Point at, tap or arrow through a bar to name it under the strip; Enter opens it.
 */
import { go } from "../lib/nav";
import { computed, ref } from "vue";
import type { ReportData } from "../types";
import { levelName } from "../lib/campaigns";
import { enc } from "../lib/href";
import { title } from "../lib/rings";
import { RAMP } from "../lib/tracks";

type Card = { row: { name: string; compare?: unknown; scored: number; topShare: number; top?: string } };
const props = defineProps<{ data: ReportData; track: { cards: readonly Card[]; pct: number | null } }>();
const cards = computed(() => props.track.cards.filter(c => !c.row.compare && c.row.scored));
const named = (c: Card) => {
  const top = c.row.top || "top";
  return title(props.data, c.row.name) + ": " + c.row.topShare + "%" + (top === "gold" ? "" : " at " + levelName(top));
};
const low = computed(() => cards.value.reduce((a, c, i) => a >= 0 && cards.value[a].row.topShare <= c.row.topShare ? a : i, -1));
const high = computed(() => cards.value.reduce((a, c, i) => a >= 0 && cards.value[a].row.topShare >= c.row.topShare ? a : i, -1));
const rest = computed(() => {
  const list = cards.value;
  return (low.value >= 0 ? "Lowest share at the top level, " + named(list[low.value]) : "Each bar is one scorecard") +
    (high.value >= 0 && high.value !== low.value && list[high.value].row.topShare > list[low.value].row.topShare ? " · highest, " + named(list[high.value]) : "") +
    " · dashed line: their average, " + props.track.pct + "%";
});
const said = computed(() => cards.value.map(c => title(props.data, c.row.name) + ": " + c.row.topShare + "% at the top level (" + levelName(c.row.top || "top") + ")"));
const on = ref(-1);
const caption = computed(() => on.value < 0 ? rest.value : named(cards.value[on.value]) + " · bar " + (on.value + 1) + " of " + cards.value.length + " · click or Enter to open it");
const open = (i: number) => { go("scorecard/" + enc(cards.value[i].row.name)); };
function click(i: number) {
  if (on.value === i) open(i);
  else on.value = i;
}
function key(event: KeyboardEvent) {
  if (event.key === "Enter" && on.value >= 0) return open(on.value);
  if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
  event.preventDefault();
  const n = cards.value.length;
  on.value = on.value < 0 ? (event.key === "ArrowRight" ? 0 : n - 1) : (on.value + (event.key === "ArrowRight" ? 1 : n - 1)) % n;
}
</script>

<template>
  <div v-if="cards.length && track.pct != null" class="mix">
    <div class="slots" role="img" tabindex="0" :aria-label="'Share at the top level, per scorecard: ' + said.join('; ') + '. Average ' + track.pct + '%.'"
      :style="{ '--avg': track.pct + '%' }" @pointerleave="on = -1" @focus="on < 0 && (on = low >= 0 ? low : 0)" @blur="on = -1" @keydown="key">
      <span v-for="(c, i) in cards" :key="c.row.name" :class="on === i ? 'slot on' : 'slot'" :style="{ '--h': c.row.topShare + '%', '--c': RAMP }"
        @pointerenter="on = i" @click="click(i)"></span>
      <span class="avg" aria-hidden="true"></span>
    </div>
    <div class="slotcap" aria-hidden="true">{{ caption }}</div>
  </div>
</template>
