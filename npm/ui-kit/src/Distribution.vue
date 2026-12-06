<script setup lang="ts">
/**
 * One value among its peers, small enough to sit beside the number: stacked dots while each peer
 * can be a dot, bars when the values are few, a smoothed curve otherwise. With `better`, the peers
 * this value beats are tinted; without it, the ones below it are. Thresholds draw as dashed lines
 * in their level's colour. The words beside it carry the meaning; the chart is `aria-hidden`.
 */
import { computed } from "vue";
import { beats, binsFor, chooseShape, density, dotsFor, scaleFor, type Better, type DistributionShape, type DistributionThreshold } from "./distribution";

/** The values to draw, which way is better, and the chart's size. */
interface Props {
  /** Every peer's value, this one's included. */
  values: readonly number[];
  /** This entity's value. */
  value: number;
  /** Which way the value improves. Left out, the chart tints the peers below the value instead of the ones it beats. */
  better?: Better;
  /** Level thresholds drawn as dashed lines in the level's colour. The scale stretches to include them. */
  thresholds?: readonly DistributionThreshold[];
  /** How to draw the peers; `auto` (the default) picks from the data. */
  shape?: DistributionShape;
  /** Width in pixels; 168 by default. */
  width?: number;
  /** Height in pixels; 38 by default. */
  height?: number;
}
const props = withDefaults(defineProps<Props>(), { better: undefined, thresholds: () => [], shape: "auto", width: 168, height: 38 });

const scale = computed(() => scaleFor(props.values, props.thresholds, props.width));
const base = computed(() => props.height - 2);
const dots = computed(() => chooseShape(props.values, props.shape) === "dots"
  ? dotsFor(props.values, props.value, scale.value, props.width, props.height, props.better) : null);
const shape = computed(() => {
  const chosen = chooseShape(props.values, props.shape);
  return chosen === "dots" && !dots.value ? "bars" : chosen;
});
const bars = computed(() => {
  if (shape.value !== "bars") return [];
  const n = Math.min(12, Math.max(2, new Set(props.values).size * 2));
  const bins = binsFor(props.values, props.value, scale.value, n, props.better);
  const top = Math.max(...bins.map(b => b.count)), bw = (props.width - 6) / n, h = (c: number) => (props.height - 10) * c / top;
  return bins.filter(b => b.count).map(b => ({ x: 3 + b.index * bw + 0.8, w: bw - 1.6, h: h(b.count), beatenH: b.mine ? 0 : h(b.beaten), mine: b.mine }));
});
const curve = computed(() => {
  if (shape.value !== "curve") return null;
  const samples = 60, ys = density(props.values, scale.value, samples), top = Math.max(...ys);
  const X = (i: number) => 3 + (props.width - 6) * i / samples, Y = (y: number) => base.value - (props.height - 10) * y / top;
  const span = scale.value.hi - scale.value.lo || 1;
  const at = Math.round((scale.value.t(props.value) - scale.value.lo) / span * samples);
  const i = Math.max(0, Math.min(samples, at));
  const [from, to] = props.better === "lower" ? [i, samples] : [0, i];
  const pts = (a: number, b: number) => ys.slice(a, b + 1).map((y, k) => `L${X(a + k).toFixed(1)},${Y(y).toFixed(1)}`).join("");
  return {
    line: "M" + pts(0, samples).slice(1),
    area: `M${X(from)},${base.value}${pts(from, to)}L${X(to)},${base.value}Z`,
    x: X(i), y: Y(ys[i]),
  };
});
const marks = computed(() => props.thresholds.map(t => ({ ...t, x: scale.value.x(t.at) })));
</script>

<template>
  <svg class="sk-distribution" :class="better ? 'is-directed' : 'is-undirected'" :width="width" :height="height" :viewBox="`0 0 ${width} ${height}`" aria-hidden="true" :data-shape="shape">
    <line class="base" x1="1" :x2="width - 1" :y1="base" :y2="base" />
    <template v-if="curve">
      <path class="beaten" :d="curve.area" />
      <path class="curve" :d="curve.line" />
    </template>
    <template v-for="(b, i) in bars" :key="'b' + i">
      <rect :class="{ mine: b.mine }" :x="b.x" :width="b.w" :y="base - b.h" :height="b.h" />
      <rect v-if="b.beatenH" class="beaten" :x="b.x" :width="b.w" :y="base - b.beatenH" :height="b.beatenH" />
    </template>
    <g v-for="(t, i) in marks" :key="'t' + i" class="threshold" :data-level="t.level" :data-met="t.met">
      <line :x1="t.x" :x2="t.x" y1="5" :y2="base" />
      <circle :cx="t.x" cy="4" r="2.6" />
    </g>
    <circle v-for="(d, i) in dots ?? []" :key="'d' + i" :class="{ mine: d.mine, beaten: d.beaten }" :cx="d.cx" :cy="d.cy" :r="d.mine ? d.r + 0.6 : d.r - 0.2" />
    <template v-if="curve">
      <line class="mine" :x1="curve.x" :x2="curve.x" :y1="curve.y" :y2="base" />
      <circle class="mine" :cx="curve.x" :cy="curve.y" r="3.4" />
    </template>
  </svg>
</template>
