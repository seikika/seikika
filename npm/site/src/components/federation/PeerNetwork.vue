<script setup lang="ts">
import { computed } from 'vue';

/** Portals that federate without a root, one gossip round at a time. A dot travels along each
 * read; links made from both sides are solid, one-sided ones dashed. Pick a portal to see what
 * it knows, whom it federates, whom it suspects, and the view it composes. */
const props = defineProps<{ trace: any; round: number; selected: string }>();
const emit = defineEmits<{ select: [key: string] }>();

const rounds = computed(() => props.trace.rounds as any[]);
const now = computed(() => rounds.value[Math.min(Math.max(props.round, 1), rounds.value.length) - 1]);
const keys = computed(() => Object.keys(now.value.nodes));
const R = computed(() => Math.max(110, keys.value.length * 26));
const pos = computed(() => new Map(keys.value.map((k, i) => {
  const a = (2 * Math.PI * i) / keys.value.length - Math.PI / 2;
  return [k, { x: R.value + 70 + R.value * Math.cos(a), y: R.value + 50 + R.value * Math.sin(a) }];
})));
const size = computed(() => ({ w: 2 * R.value + 140, h: 2 * R.value + 100 }));

const edges = computed(() => {
  const out: { a: string; b: string; mutual: boolean }[] = [];
  for (const [a, n] of Object.entries(now.value.nodes as Record<string, any>)) {
    for (const b of n.links as string[]) {
      const mutual = (now.value.nodes[b]?.links ?? []).includes(a);
      if (!mutual || a < b) out.push({ a, b, mutual });
    }
  }
  return out;
});
const line = (a: string, b: string) => {
  const p = pos.value.get(a)!, q = pos.value.get(b)!;
  return `M${p.x},${p.y} L${q.x},${q.y}`;
};

const me = computed(() => props.selected && now.value.nodes[props.selected]);
function relation(k: string): string {
  const n = now.value.nodes[k];
  if (!n.up) return 'down';
  if (!me.value) return 'plain';
  if (k === props.selected) return 'self';
  if (me.value.suspect.includes(k)) return 'suspect';
  if (me.value.federated.includes(k)) return 'federated';
  if (me.value.known.includes(k)) return 'known';
  return 'unknown';
}
const view = computed(() => props.trace.views?.[props.selected]);
const last = computed(() => props.round >= rounds.value.length);
</script>

<template>
  <div class="evo-peers">
    <div class="fed-scroll" tabindex="0">
      <svg :viewBox="`0 0 ${size.w} ${size.h}`" :width="size.w" role="group" :aria-label="`Round ${now.round}: ${keys.length} portals`">
        <defs>
          <marker id="evo-arrow" viewBox="0 0 10 10" refX="30" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
            <path d="M0,0 L10,5 L0,10 z" class="evo-arrowhead" />
          </marker>
        </defs>
        <path v-for="e in edges" :key="e.a + '>' + e.b" :d="line(e.a, e.b)" :class="['evo-link', { oneway: !e.mutual }]"
          :marker-end="e.mutual ? undefined : 'url(#evo-arrow)'" />
        <g :key="'reads' + now.round">
          <circle v-for="([reader, peer], i) in now.reads" :key="i" r="3.5" class="evo-msg">
            <animateMotion :path="line(peer, reader)" dur="0.9s" fill="freeze" />
          </circle>
        </g>
        <g v-for="k in keys" :key="k" class="evo-peer" :data-r="relation(k)" tabindex="0" role="button"
          :aria-pressed="k === selected" @click="emit('select', k)" @keydown.enter="emit('select', k)" @keydown.space.prevent="emit('select', k)" :aria-label="k"
          :transform="`translate(${pos.get(k)!.x},${pos.get(k)!.y})`">
          <title>{{ k }}: knows {{ now.nodes[k].known.length }}, federates {{ now.nodes[k].federated.length }}</title>
          <circle r="24" />
          <text y="4" text-anchor="middle" class="count">{{ now.nodes[k].known.length }}</text>
          <text y="40" text-anchor="middle" class="name">{{ k }}</text>
        </g>
      </svg>
    </div>
    <div class="evo-peer-side">
      <p v-if="now.events.length" class="evo-event" role="status">
        Round {{ now.round }}: <span v-for="(e, n) in now.events" :key="n">{{ e.event }} {{ e.from ?? e.node ?? '' }}{{ e.to ? ' → ' + e.to : '' }}{{ e.groups ? ' ' + e.groups.map((g: string[]) => '{' + g.join(', ') + '}').join(' | ') : '' }}{{ n < now.events.length - 1 ? '; ' : '' }}</span>
      </p>
      <p v-else class="fed-muted">Round {{ now.round }}: {{ now.reads.length }} reads, no events.</p>
      <template v-if="me">
        <h4>{{ selected }}</h4>
        <p><strong>Knows</strong> {{ me.known.join(', ') }}</p>
        <p><strong>Federates</strong> (mutual links all the way) {{ me.federated.join(', ') }}</p>
        <p v-if="me.suspect.length"><strong>Suspects</strong> {{ me.suspect.join(', ') }}</p>
        <div v-if="last && view">
          <p><strong>Its own view</strong>, evaluated by Seikika:
            <span class="fed-status" :data-s="view.valid ? 'ok' : 'error'">{{ view.valid ? 'every portal valid' : `invalid: ${view.invalid.join(', ')}` }}</span></p>
          <ul v-if="view.findings.length" class="fed-list">
            <li v-for="(f, n) in view.findings.slice(0, 6)" :key="n"><span class="fed-status" :data-s="f.severity">{{ f.severity }}</span> <code>{{ f.code }}</code> {{ f.term }}</li>
          </ul>
          <p v-else class="fed-muted">No vocabulary findings between these peers.</p>
        </div>
        <p v-else-if="!last" class="fed-muted">Its composed view is evaluated after the last round.</p>
      </template>
      <p v-else class="fed-muted">Pick a portal to see what it knows. The number in each is how many portals it has heard of.</p>
      <ul class="fed-legend">
        <li><span class="sw" data-r="self"></span> picked</li><li><span class="sw" data-r="federated"></span> federated</li>
        <li><span class="sw" data-r="known"></span> known, not federated</li><li><span class="sw" data-r="suspect"></span> suspected</li>
        <li><span class="sw" data-r="down"></span> not publishing</li>
      </ul>
    </div>
  </div>
</template>

<style>
.evo-peers { display: grid; gap: 1rem; grid-template-columns: minmax(0, 3fr) minmax(14rem, 2fr); align-items: start; }
@media (max-width: 50rem) { .evo-peers { grid-template-columns: 1fr; } }
.evo-peers svg { display: block; max-width: 100%; height: auto; }
.evo-link { stroke: var(--sl-color-gray-3); stroke-width: 1.6; }
.evo-link.oneway { stroke-dasharray: 5 4; }
.evo-arrowhead { fill: var(--sl-color-gray-3); }
.evo-msg { fill: var(--sl-color-accent); }
.evo-peer { cursor: pointer; }
.evo-peer circle, .evo-peers .sw { fill: var(--sl-color-black); stroke: var(--sl-color-gray-3); stroke-width: 2; }
.evo-peer:focus { outline: none; }
.evo-peer:focus-visible circle { stroke-width: 5; stroke: var(--sl-color-accent); }
.evo-peer[data-r='self'] circle, .evo-peers .sw[data-r='self'] { stroke: var(--sl-color-accent); stroke-width: 4; }
.evo-peer[data-r='federated'] circle, .evo-peers .sw[data-r='federated'] { stroke: var(--fed-ok); fill: color-mix(in srgb, var(--fed-ok) 18%, var(--sl-color-black)); }
.evo-peer[data-r='known'] circle, .evo-peers .sw[data-r='known'] { stroke: var(--fed-warn); }
.evo-peer[data-r='suspect'] circle, .evo-peers .sw[data-r='suspect'] { stroke: var(--fed-error); stroke-dasharray: 4 3; }
.evo-peer[data-r='down'] circle, .evo-peers .sw[data-r='down'] { stroke: var(--sl-color-gray-5); fill: var(--sl-color-gray-6); }
.evo-peer[data-r='unknown'] { opacity: .45; }
.evo-peer text.count { fill: var(--sl-color-white); font-size: 13px; font-weight: 650; }
.evo-peer text.name { fill: var(--sl-color-gray-2); font-size: 11px; }
.evo-peers .fed-legend { list-style: none; padding: 0; }
.evo-peers .sw { display: inline-block; inline-size: .8em; block-size: .8em; border: 2px solid var(--sl-color-gray-3); border-radius: 50%; vertical-align: middle; background: var(--sl-color-black); }
.evo-peers .sw[data-r='self'] { border-color: var(--sl-color-accent); }
.evo-peers .sw[data-r='federated'] { border-color: var(--fed-ok); background: color-mix(in srgb, var(--fed-ok) 30%, transparent); }
.evo-peers .sw[data-r='known'] { border-color: var(--fed-warn); }
.evo-peers .sw[data-r='suspect'] { border-color: var(--fed-error); border-style: dashed; }
.evo-peers .sw[data-r='down'] { border-color: var(--sl-color-gray-5); background: var(--sl-color-gray-6); }
.evo-event { border-left: 3px solid var(--sl-color-accent); padding-left: .6rem; }
.evo-peer-side h4 { margin: .4rem 0; }
.evo-peer-side p { margin: .3rem 0; }
@media (prefers-reduced-motion: reduce) { .evo-msg { display: none; } }
</style>
