<script setup lang="ts">
import { computed } from 'vue';
import { layoutTeams, palette, type Result } from '../../lib/federation';

/** The organization chart: reporting lines solid, interactions dashed, portal owners bold. */
const props = defineProps<{ result: Result }>();
const W = 156, H = 50, SX = 176, SY = 96, PAD = 14;
const color = computed(() => palette(props.result));
const teams = computed(() => props.result.teamOrder.map((id) => props.result.teams[id]).filter(Boolean));
const layout = computed(() => layoutTeams(teams.value));
const at = computed(() => new Map(layout.value.nodes.map((n) => [n.id, { x: PAD + n.x * SX, y: PAD + n.y * SY }])));
const runsPortal = computed(() => new Set(Object.values(props.result.portals ?? {}).map((p) => p.team)));
const width = computed(() => PAD * 2 + (layout.value.width - 1) * SX + W);
const height = computed(() => PAD * 2 + (layout.value.height - 1) * SY + H + 6);
const short = (s: string, n = 24) => (s.length > n ? `${s.slice(0, n - 1)}…` : s);
const edges = computed(() =>
  teams.value.filter((t) => t.parent && at.value.has(t.parent)).map((t) => {
    const a = at.value.get(t.parent!)!, b = at.value.get(t.id)!;
    const mid = (a.y + H + b.y) / 2;
    return { id: t.id, d: `M${a.x + W / 2},${a.y + H} V${mid} H${b.x + W / 2} V${b.y}` };
  }));
const links = computed(() =>
  teams.value.flatMap((t) => (t.interactions ?? []).filter((i) => at.value.has(i.with)).map((i) => {
    const a = at.value.get(t.id)!, b = at.value.get(i.with)!;
    const [ax, ay, bx, by] = [a.x + W / 2, a.y + H / 2, b.x + W / 2, b.y + H / 2];
    const bend = Math.max(36, Math.abs(ax - bx) / 4);
    const cy = Math.min(ay, by) - bend;
    return { key: `${t.id}-${i.with}-${i.mode}`, d: `M${ax},${a.y} C${ax},${cy} ${bx},${cy} ${bx},${b.y}`, x: (ax + bx) / 2, y: cy + bend / 4, mode: i.mode };
  })));
const types = computed(() => [...new Set(teams.value.map((t) => t.type))]);
</script>

<template>
  <figure class="fed-org">
    <div class="fed-scroll" tabindex="0">
      <svg :viewBox="`0 0 ${width} ${height}`" :width="width" :height="height" role="img"
        :aria-label="`Organization chart of ${result.title}: ${teams.length} teams`">
        <path v-for="e in edges" :key="e.id" class="edge" :d="e.d" />
        <g v-for="l in links" :key="l.key">
          <path class="link" :d="l.d" />
          <text class="link-label" :x="l.x" :y="l.y" text-anchor="middle">{{ l.mode }}</text>
        </g>
        <g v-for="t in teams" :key="t.id" class="node" :class="{ portal: runsPortal.has(t.id) }" :data-c="color(t.id)"
          :transform="`translate(${at.get(t.id)?.x ?? 0},${at.get(t.id)?.y ?? 0})`">
          <title>{{ t.title }} ({{ t.type }}){{ runsPortal.has(t.id) ? ', runs a portal' : '' }}</title>
          <rect :width="W" :height="H" rx="8" />
          <rect class="bar" x="0" y="0" width="5" :height="H" rx="2" />
          <text x="13" y="21">{{ short(t.title) }}</text>
          <text class="type" x="13" y="38">{{ t.type }}{{ runsPortal.has(t.id) ? ' · portal' : '' }}</text>
        </g>
      </svg>
    </div>
    <figcaption class="fed-legend">
      <span>Solid line: reports to</span><span>Dashed line: interaction</span><span>Bold border: runs a portal</span>
      <span>Team types: {{ types.join(', ') }}</span>
    </figcaption>
  </figure>
</template>
