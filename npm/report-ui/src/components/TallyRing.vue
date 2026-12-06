<script setup lang="ts">
/** A comparison's standing: one segment per factor, coloured ahead, at parity or behind (`tallyRing`). */
import { computed } from "vue";
import { tallyWords } from "../lib/rings";
import { standingColor } from "../lib/tracks";

const props = withDefaults(defineProps<{ v: Record<string, number> & { ahead: number; unknown: number }; n: number; size?: number; bare?: boolean }>(), { size: 52 });
const c = computed(() => props.size / 2);
const r = computed(() => c.value - 5);
const segments = computed(() => {
  const circ = 2 * Math.PI * r.value;
  const seg = circ / Math.max(props.n, 1);
  const gap = props.n > 1 ? Math.min(4, seg / 3) : 0;
  const out: { stroke: string; dash: string; offset: number }[] = [];
  for (const k of ["ahead", "parity", "behind", "unknown"]) {
    for (let j = 0; j < (props.v[k] || 0); j++) out.push({ stroke: standingColor(k), dash: seg - gap + " " + (circ - seg + gap), offset: -out.length * seg });
  }
  return out;
});
const text = computed(() => props.n && props.v.unknown >= props.n ? "—" : props.v.ahead + "/" + props.n);
</script>

<template>
  <svg class="ring tally" :width="size" :height="size" :viewBox="'0 0 ' + size + ' ' + size" role="img" :aria-label="tallyWords(v, n)">
    <circle v-for="(s, i) in segments" :key="i" :cx="c" :cy="c" :r="r" fill="none" :stroke="s.stroke" stroke-width="6"
      :stroke-dasharray="s.dash" :stroke-dashoffset="s.offset" :transform="'rotate(-90 ' + c + ' ' + c + ')'" />
    <text v-if="!bare" x="50%" y="50%" text-anchor="middle" dominant-baseline="central"
      :style="size > 70 ? 'font-size:18px' : text.length > 3 ? 'font-size:12px' : ''">{{ text }}</text>
  </svg>
</template>
