<script setup lang="ts">
import { computed, ref } from 'vue';

/** Share of the upstream the catalog holds current, every 5 virtual seconds, for both arms.
 * Seikika is solid, the hand-rolled sync dashed; both are labelled at their ends. */
const props = defineProps<{ seikika: [number, number][]; hand: [number, number][] }>();
const W = 720, H = 240, L = 40, R = 96, T = 12, B = 28;
const tMax = computed(() => Math.max(1, ...props.seikika.map((p) => p[0]), ...props.hand.map((p) => p[0])));
const x = (t: number) => L + (t / tMax.value) * (W - L - R);
const y = (v: number) => T + (1 - v) * (H - T - B);
const path = (pts: [number, number][]) => pts.map((p, i) => `${i ? 'L' : 'M'}${x(p[0]).toFixed(1)},${y(p[1]).toFixed(1)}`).join('');
const minutes = computed(() => Array.from({ length: Math.floor(tMax.value / 60_000) + 1 }, (_, i) => i).filter((m) => m % Math.max(1, Math.ceil(tMax.value / 60_000 / 8)) === 0));
const ends = computed(() => {
  const a = props.seikika.at(-1), b = props.hand.at(-1);
  if (!a || !b) return [];
  let ya = y(a[1]), yb = y(b[1]);
  if (Math.abs(ya - yb) < 14) { const mid = (ya + yb) / 2; ya = mid + (ya <= yb ? -7 : 7); yb = mid + (ya <= yb ? 7 : -7); }
  return [{ cls: 'seikika', text: `Seikika ${Math.round(a[1] * 100)}%`, y: ya }, { cls: 'hand', text: `Hand-rolled ${Math.round(b[1] * 100)}%`, y: yb }];
});
const hover = ref<number | null>(null);
const svg = ref<SVGSVGElement>();
function move(e: PointerEvent) {
  const box = svg.value!.getBoundingClientRect();
  const px = ((e.clientX - box.left) / box.width) * W;
  const t = ((px - L) / (W - L - R)) * tMax.value;
  let best = 0;
  props.seikika.forEach((p, i) => { if (Math.abs(p[0] - t) < Math.abs(props.seikika[best][0] - t)) best = i; });
  hover.value = px < L || px > W - R ? null : best;
}
const at = computed(() => (hover.value === null ? null : { s: props.seikika[hover.value], h: props.hand[hover.value] }));
const pct = (v?: number) => (v === undefined ? '–' : `${Math.round(v * 100)}%`);
</script>

<template>
  <figure class="cx-chart" style="position: relative; margin: 0">
    <figcaption class="cx-row fed-muted" style="margin-bottom: .3rem">
      <span><span class="cx-swatch" style="--c: var(--cx-seikika)" />Seikika</span>
      <span><span class="cx-swatch dashed" style="--c: var(--cx-hand)" />Hand-rolled sync</span>
      <span>· share of upstream records the catalog holds current</span>
    </figcaption>
    <svg ref="svg" :viewBox="`0 0 ${W} ${H}`" role="img" aria-label="Catalog freshness over virtual time; the tables below hold the same figures"
      @pointermove="move" @pointerleave="hover = null">
      <g class="axis">
        <g v-for="v in [0, 0.25, 0.5, 0.75, 1]" :key="v">
          <line class="grid" :x1="L" :x2="W - R" :y1="y(v)" :y2="y(v)" />
          <text :x="L - 6" :y="y(v) + 4" text-anchor="end">{{ v * 100 }}%</text>
        </g>
        <text v-for="m in minutes" :key="m" :x="x(m * 60_000)" :y="H - 8" text-anchor="middle">{{ m }} min</text>
      </g>
      <path class="series hand" :d="path(hand)" />
      <path class="series seikika" :d="path(seikika)" />
      <text v-for="e in ends" :key="e.cls" class="label" :x="W - R + 6" :y="e.y + 4">{{ e.text }}</text>
      <g v-if="at">
        <line class="cross" :x1="x(at.s[0])" :x2="x(at.s[0])" :y1="T" :y2="H - B" />
        <circle class="dot" r="4" :cx="x(at.s[0])" :cy="y(at.s[1])" style="fill: var(--cx-seikika)" />
        <circle v-if="at.h" class="dot" r="4" :cx="x(at.h[0])" :cy="y(at.h[1])" style="fill: var(--cx-hand)" />
      </g>
    </svg>
    <div v-if="at" class="cx-tip" :style="{ left: `${(x(at.s[0]) / W) * 100}%`, top: `calc(${(y(Math.min(at.s[1], at.h?.[1] ?? 1)) / H) * 100}% + 2.2rem)`, transform: 'translate(-50%, 0)' }">
      {{ (at.s[0] / 1000).toFixed(0) }} s · Seikika {{ pct(at.s[1]) }} · hand-rolled {{ pct(at.h?.[1]) }}
    </div>
  </figure>
</template>
