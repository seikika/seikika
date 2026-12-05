<script setup lang="ts">
import { computed } from 'vue';

/** One state of an organization as the evolution simulator draws it: portals as boxes in a tree,
 * which glide to their new place when a step moves them. A portal read by two parents (the joint
 * state) shows twice, its second place dashed; a portal with no parent that had one is orphaned. */
interface Portal { key: string; portal: string; mirror: boolean; parent: string | null; includes: { key: string; version: string | null }[]; valid: boolean; errors: number }
const props = defineProps<{ portals: Portal[]; rooted: string[]; focus?: string }>();

const W = 132, H = 40, GX = 18, GY = 44;
const layout = computed(() => {
  const byParent = new Map<string | null, Portal[]>();
  for (const p of props.portals) {
    const list = byParent.get(p.parent) ?? [];
    list.push(p);
    byParent.set(p.parent, list);
  }
  const pos = new Map<string, { x: number; y: number }>();
  let leaf = 0;
  const place = (p: Portal, depth: number): number => {
    const kids = byParent.get(p.key) ?? [];
    let x: number;
    if (!kids.length) x = leaf++ * (W + GX);
    else {
      const xs = kids.map((k) => place(k, depth + 1));
      x = (xs[0] + xs[xs.length - 1]) / 2;
    }
    pos.set(p.key, { x, y: depth * (H + GY) });
    return x;
  };
  for (const root of byParent.get(null) ?? []) place(root, 0);
  const width = Math.max(leaf, 1) * (W + GX);
  const height = Math.max(...[...pos.values()].map((p) => p.y), 0) + H;
  return { pos, width, height };
});

const edges = computed(() => props.portals.filter((p) => p.parent && layout.value.pos.has(p.parent)).map((p) => {
  const a = layout.value.pos.get(p.parent!)!, b = layout.value.pos.get(p.key)!;
  return { key: p.key, mirror: p.mirror, d: `M${a.x + W / 2},${a.y + H} C${a.x + W / 2},${a.y + H + GY / 2} ${b.x + W / 2},${b.y - GY / 2} ${b.x + W / 2},${b.y}` };
}));

function state(p: Portal): string {
  if (!p.valid || p.errors) return 'error';
  if (p.mirror) return 'joint';
  if (!p.parent && props.rooted.includes(p.portal)) return 'orphan';
  return 'ok';
}
const label = (p: Portal) => p.portal.length > 17 ? p.portal.slice(0, 16) + '…' : p.portal;
const allVersions = (p: Portal) => p.includes.filter((i) => i.version).map((i) => `${i.key.split('@')[0]} ${i.version}`).join(' · ');
const versions = (p: Portal) => {
  const text = allVersions(p);
  return text.length > 22 ? text.slice(0, 21) + '…' : text;
};
const title = (p: Portal) => ({
  error: `${p.portal}: ${p.errors || 'an'} error${p.errors === 1 ? '' : 's'} this state added`,
  joint: `${p.portal}, also read by a second parent (the joint state)`,
  orphan: `${p.portal}: no parent reads it, so its results reach no root`,
  ok: `${p.portal}: valid`,
})[state(p)] + (allVersions(p) ? `. Standards: ${allVersions(p)}` : '');
</script>

<template>
  <div class="fed-scroll" tabindex="0">
    <svg :viewBox="`-6 -6 ${layout.width + 12} ${layout.height + 12}`" :width="layout.width + 12" role="img"
      :aria-label="`Organization with ${portals.length} portals`" class="evo-graph">
      <path v-for="e in edges" :key="'e' + e.key" :d="e.d" :class="['evo-edge', { mirror: e.mirror }]" />
      <g v-for="p in portals" :key="p.key" class="evo-node" :data-s="state(p)" :data-focus="focus && p.portal === focus ? 'y' : undefined"
        :style="{ transform: `translate(${layout.pos.get(p.key)?.x ?? 0}px, ${layout.pos.get(p.key)?.y ?? 0}px)` }">
        <title>{{ title(p) }}</title>
        <rect :width="W" :height="H" rx="7" />
        <text x="8" y="16" class="name">{{ label(p) }}<tspan v-if="state(p) === 'error'" class="mark"> ✗</tspan><tspan v-else-if="state(p) === 'orphan'" class="mark"> ⌀</tspan></text>
        <text x="8" y="31" class="ver">{{ versions(p) }}</text>
      </g>
    </svg>
  </div>
</template>

<style>
.evo-graph { display: block; overflow: visible; }
.evo-edge { fill: none; stroke: var(--sl-color-gray-4); stroke-width: 1.4; }
.evo-edge.mirror { stroke: var(--fed-warn); stroke-dasharray: 5 4; }
.evo-node { transition: transform .6s ease-in-out; }
.evo-node rect { fill: var(--sl-color-black); stroke: var(--fed-ok); stroke-width: 2; transition: stroke .3s; }
.evo-node[data-s='error'] rect { stroke: var(--fed-error); stroke-width: 3; }
.evo-node[data-s='joint'] rect { stroke: var(--fed-warn); stroke-dasharray: 6 4; }
.evo-node[data-s='orphan'] rect { stroke: var(--fed-error); stroke-dasharray: 3 3; }
.evo-node[data-focus='y'] rect { stroke-width: 4; }
.evo-node text.name { fill: var(--sl-color-white); font-size: 12px; font-weight: 650; }
.evo-node text.ver { fill: var(--sl-color-gray-3); font-size: 10px; }
.evo-node .mark { fill: var(--fed-error); }
@media (prefers-reduced-motion: reduce) { .evo-node { transition: none; } }
</style>
