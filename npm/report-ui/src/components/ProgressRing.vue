<script setup lang="ts">
/** A share as a ring whose arc grows to `pct`, with an optional target tick (`ring`). */
import { computed } from "vue";
import { useGrown } from "../lib/motion";

const props = withDefaults(defineProps<{
  pct: number | null | undefined;
  size?: number;
  color?: string;
  /** The text in the middle; defaults to the percentage. */
  text?: string | number | null;
  target?: number | null;
  /** Accessible name; defaults to the percentage. */
  label?: string;
  bare?: boolean;
}>(), { size: 52, color: "var(--accent)" });
const grown = useGrown();
const r = computed(() => props.size / 2 - 5);
const circ = computed(() => 2 * Math.PI * r.value);
const mid = computed(() => props.size / 2);
const shown = computed(() => String(props.text != null ? props.text : props.pct == null ? "—" : props.pct + "%"));
const offset = computed(() => props.pct == null || !grown.value ? circ.value : circ.value * (1 - Math.max(0, Math.min(100, props.pct)) / 100));
const tick = computed(() => {
  if (props.target == null || props.target >= 100) return null;
  const a = (props.target / 100) * 2 * Math.PI - Math.PI / 2;
  return { x1: mid.value + (r.value - 5) * Math.cos(a), y1: mid.value + (r.value - 5) * Math.sin(a), x2: mid.value + (r.value + 5) * Math.cos(a), y2: mid.value + (r.value + 5) * Math.sin(a) };
});
</script>

<template>
  <svg class="ring" :width="size" :height="size" :viewBox="'0 0 ' + size + ' ' + size" role="img" :aria-label="label || pct + '%'">
    <circle :cx="mid" :cy="mid" :r="r" fill="none" stroke="var(--line)" stroke-width="6" />
    <circle v-if="pct != null" :cx="mid" :cy="mid" :r="r" fill="none" :stroke="color" stroke-width="6" stroke-linecap="round"
      :stroke-dasharray="circ" :stroke-dashoffset="offset" :transform="'rotate(-90 ' + mid + ' ' + mid + ')'" />
    <line v-if="tick" v-bind="tick" stroke="var(--fg)" stroke-width="2" />
    <text v-if="!bare" x="50%" y="50%" text-anchor="middle" dominant-baseline="central"
      :style="size > 70 ? 'font-size:18px' : shown.length > 3 ? 'font-size:12px' : ''">{{ shown }}</text>
  </svg>
</template>
