<script setup lang="ts">
/** What a track card's ring, bars and medal mean, in place of a paragraph (`trackKey`). */
import { computed } from "vue";
import { levelName } from "../lib/campaigns";
import { LADDER } from "../lib/rules";
import { RAMP, standingColor } from "../lib/tracks";
import MedalIcon from "./MedalIcon.vue";

const props = defineProps<{ tracks: readonly { compare?: boolean; cards?: readonly { floor?: string | null }[] }[] }>();
const compare = computed(() => props.tracks.some(t => t.compare));
const quoted = computed(() => {
  for (const t of props.tracks) for (const c of t.cards || []) {
    if (c.floor && c.floor !== "none" && LADDER.indexOf(c.floor) < 0) return c.floor;
  }
  return null;
});
</script>

<template>
  <details class="keyd">
    <summary>How to read: one bar per scorecard, and the ring is their average</summary>
    <div class="legend trackkey">
      <b>Ring, share at the top level:</b>
      <span><span class="dot" :style="{ background: RAMP }"></span>the green arc's length is the share; grey is not scored</span>
      <span class="slot-key"><b>Bars:</b><span class="slots mini" aria-hidden="true" style="--avg:55%"><span v-for="p in [80, 30, 55]" :key="p" class="slot" :style="{ '--h': p + '%', '--c': RAMP }"></span><span class="avg"></span></span>one per scorecard, its share at the top level (point at, tap or arrow through a bar to name it under the strip); dashed: their average, the ring</span>
      <template v-if="compare">
        <b>Segmented ring, one per factor:</b>
        <span><span class="dot" :style="{ background: standingColor('ahead') }"></span>ahead</span>
        <span><span class="dot" :style="{ background: standingColor('parity') }"></span>at parity</span>
        <span><span class="dot" :style="{ background: standingColor('behind') }"></span>behind</span>
      </template>
      <span class="medal-key"><b>Medal:</b><MedalIcon level="bronze" :size="16" />its weakest entity's level ·<MedalIcon level="none" :size="16" />none</span>
      <span v-if="quoted">{{ "A quoted level such as " + levelName(quoted) + " is its scorecard's own name for a level." }}</span>
    </div>
  </details>
</template>
