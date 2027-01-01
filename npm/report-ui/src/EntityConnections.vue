<script setup lang="ts">
/**
 * Inspect the directly related records and checks for one selected item.
 * @pageId entity.map
 * @audience maintainer
 * @task inspect-connections
 * @alternative catalog.map - A schema diagram explains possible relationships.
 */
import { computed, ref, useId, watchPostEffect } from "vue";
import type { CatalogReport } from "./types";
import type { Summary } from "./lib/summary";
import { entityConnections, entityMapHref, type Connection } from "./lib/entity-connections";
import { relationshipPeerName } from "./lib/entity-relations";
import { kindTitle } from "./lib/kind-title";
import { hrefTo, rememberMapFilter } from "./lib/nav";
import { catalogEntityPath } from "./lib/routes";
import { plural } from "./lib/words";
import ItemChecks from "./views/ItemChecks.vue";
import EntityCrumbs from "./views/EntityCrumbs.vue";

const props = defineProps<{ data: CatalogReport; summary: Summary; id: string; name: string; scope?: string; previous?: string; origin?: string; filter?: string }>();
const query = ref(props.filter ?? "");
function updateQuery(value: string) {
  query.value = value;
  limit.value = 30;
  rememberMapFilter(value);
}
const observed = computed(() => entityConnections(props.data, props.id, props.summary.kindOf, props.scope));
const ambiguousNames = computed(() => {
  const names = new Map<string, string>();
  const repeated = new Set<string>();
  for (const { name, peer } of observed.value.edges) {
    if (names.has(name) && names.get(name) !== peer) repeated.add(name);
    names.set(name, peer);
  }
  return repeated;
});
const filtered = computed(() => {
  const needle = query.value.trim().toLocaleLowerCase();
  return observed.value.edges.filter(edge => !needle || [edge.label, edge.arrow, edge.relation, edge.kind, edge.name, edge.peer, edge.source]
    .some(value => value.toLocaleLowerCase().includes(needle)));
});
const directions = ["incoming", "outgoing"] as const;
const lanes = computed(() => directions.map(direction => {
  const rows = filtered.value.filter(edge => edge.direction === direction);
  if (props.origin) rows.sort((a,b) => Number(b.peer === props.origin) - Number(a.peer === props.origin));
  return { direction, rows: rows.slice(0, 3), count: rows.length };
}));
const shown = computed(() => lanes.value.reduce((total, lane) => total + lane.rows.length, 0));
const recordHref = computed(() => hrefTo(catalogEntityPath(props.data, props.id)
  + (props.scope !== undefined ? "?" + new URLSearchParams({ scope: props.scope }) : "")));
const previousName = computed(() => props.previous && Object.hasOwn(props.summary.kindOf, props.previous)
  ? relationshipPeerName(props.data, props.previous) : undefined);
const focusKind = computed(() => kindTitle(props.data, props.summary.kindOf[props.id]));
// Connect the measured card edges so a second row and a wrapped label still point to the focus.
const board = ref<HTMLElement>();
const marker = useId();
const paths = ref<string[]>([]);
watchPostEffect(onCleanup => {
  void lanes.value;
  const host = board.value;
  if (!host) return;
  const focus = host.querySelector<HTMLElement>(".focus-card")!;
  const peers = [...host.querySelectorAll<HTMLElement>(".peer")];
  function draw() {
    if (!host) return;
    const origin = host.getBoundingClientRect();
    const center = focus.getBoundingClientRect();
    paths.value = peers.map(peer => {
      const bounds = peer.getBoundingClientRect();
      const incoming = Boolean(peer.closest(".incoming"));
      const start = incoming ? bounds : center;
      const end = incoming ? center : bounds;
      const x1 = start.right - origin.left;
      const x2 = end.left - origin.left;
      const y1 = start.top + start.height / 2 - origin.top;
      const y2 = end.top + end.height / 2 - origin.top;
      // Keep horizontal space by the peer for its relationship label.
      const elbow = incoming ? x2 - 8 : x1 + 8;
      return `M ${x1} ${y1} H ${elbow} V ${y2} H ${x2 - 2}`;
    });
  }
  draw();
  const resize = new ResizeObserver(draw);
  for (const element of [host, focus, ...peers]) resize.observe(element);
  onCleanup(() => resize.disconnect());
});
const limit = ref(30);
const ledger = ref<HTMLDetailsElement>();
function listConnections() {
  if (!ledger.value) return;
  ledger.value.open = true;
  ledger.value.querySelector("summary")?.focus();
}
/** Reads along the arrow, so an incoming one starts at the other entity. */
function sentence(edge: Connection) {
  return edge.direction === "incoming"
    ? edge.name + ": " + edge.arrow + " " + props.name
    : props.name + ": " + edge.arrow + " " + edge.name;
}
</script>

<template>
  <article class="connections view" data-focus>
    <EntityCrumbs :id="id" :data="data" :summary="summary" />
    <header class="connections-header">
      <div><div class="kicker">Entity connections</div><h2>{{ name }}</h2>
        <p class="sub">{{ focusKind }} · Direct connections<span v-if="data.snapshot != null"> · Snapshot {{ data.snapshot }}</span></p>
      </div>
      <a class="sk-button" :href="recordHref">Open record</a>
    </header>
    <ItemChecks :id="id" :data="data" :scope="scope" />
    <a v-if="previous && previousName && previous !== id" :href="entityMapHref(previous, scope)" class="previous">‹ Return to {{ previousName }}</a>
    <p v-if="!observed.published" role="status">Relationship observations are unavailable for this entity in this scope.</p>
    <p v-else-if="!observed.edges.length" role="status">No visible connections for this entity in this scope.</p>
    <p v-if="observed.published && observed.unavailable.length" class="sub">
      Relationship observations unavailable from {{ observed.unavailable.join(", ") }}.
    </p>
    <template v-if="observed.edges.length">
      <div class="tools">
        <label>Find a connection<input :value="query" type="search" placeholder="Entity or relationship" @input="updateQuery(($event.target as HTMLInputElement).value)" /></label>
        <p class="sub" role="status">{{ shown }} of {{ plural(observed.edges.length, "visible connection") }} shown</p>
      </div>
      <p v-if="!filtered.length">No matching connections. <button type="button" class="link" @click="updateQuery('')">Clear search</button></p>
      <div v-else ref="board" class="board" role="group" aria-label="Direct relationship map">
        <svg class="connectors" aria-hidden="true" focusable="false">
          <defs><marker :id="marker" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="6" markerHeight="6" orient="auto"><path d="m1 1 6 3-6 3" /></marker></defs>
          <path v-for="(path, index) in paths" :key="index" :d="path" :marker-end="'url(#' + marker + ')'" />
        </svg>
        <div class="focus">
          <h3>In focus</h3>
          <div class="focus-card"><strong>{{ name }}</strong><small>{{ focusKind }}</small></div>
        </div>
        <div v-for="lane in lanes" :key="lane.direction" class="lane" :class="lane.direction">
          <h3>{{ lane.direction === "incoming" ? "Incoming" : "Outgoing" }} <span>{{ lane.count }}</span></h3>
          <p v-if="!lane.count" class="empty">{{ query ? "No matches" : "None visible" }}</p>
          <ul v-else>
            <li v-for="edge in lane.rows" :key="edge.key">
              <div class="edge" aria-hidden="true"><span>{{ edge.arrow }}</span></div>
              <a class="peer" :href="entityMapHref(edge.peer, scope)">
                <strong>{{ edge.name }} <span aria-hidden="true">›</span></strong>
                <small v-if="edge.peer === origin">Selected connection</small>
                <small v-if="edge.peer === origin || ambiguousNames.has(edge.name)">{{ edge.peer }}</small>
                <small>{{ edge.kind }} · {{ edge.arrow }}</small>
                <small>{{ edge.source }}</small>
                <small class="mobile-edge">{{ sentence(edge) }}</small>
              </a>
            </li>
          </ul>
          <button v-if="lane.count > lane.rows.length" class="link more" type="button" @click="listConnections">{{ lane.count - lane.rows.length }} more {{ lane.direction }} · Open list</button>
        </div>
      </div>
      <details v-if="filtered.length" ref="ledger" class="ledger">
        <summary>List {{ plural(filtered.length, "connection") }}</summary>
        <ul>
          <li v-for="edge in filtered.slice(0, limit)" :key="edge.key">
            <span class="sub">{{ edge.kind }} · {{ edge.source }}</span>
            <small v-if="ambiguousNames.has(edge.name)">{{ edge.peer }}</small>
            <div v-if="edge.direction === 'incoming'"><a :href="entityMapHref(edge.peer, scope)">{{ edge.name }}</a>: {{ edge.arrow }} {{ name }}</div>
            <div v-else>{{ name }}: {{ edge.arrow }} <a :href="entityMapHref(edge.peer, scope)">{{ edge.name }}</a></div>
          </li>
        </ul>
        <button v-if="filtered.length > limit" class="sk-button" type="button" @click="limit += 30">Show {{ Math.min(30, filtered.length - limit) }} more connections</button>
      </details>
    </template>
  </article>
</template>

<style scoped>
.connections { min-inline-size:0; container-type:inline-size; overflow-wrap:anywhere; }
.connections-header,.tools { display:flex; align-items:center; flex-wrap:wrap; justify-content:space-between; gap:var(--space-3); }
.connections-header h2 { font-size:var(--font-size-2xl); }
.connections-header p,.tools p { margin:0; }
.kicker { color:var(--muted); font-size:var(--font-size-sm); font-weight:var(--font-weight-semibold); }
.previous { display:inline-block; margin-block-start:var(--space-2); }
.tools { margin-block:var(--space-4); align-items:end; }
.tools label { display:grid; gap:4px; font-weight:var(--font-weight-semibold); max-width:100%; }
.tools input { margin:0; min-width:0; }
.board { position:relative; display:grid; grid-template-columns:minmax(0,1fr) minmax(0,.6fr) minmax(0,1fr); grid-template-areas:"incoming focus outgoing"; align-items:start; border-block:1px solid var(--line); padding-block:var(--space-4); }
.connectors { position:absolute; inset:0; width:100%; height:100%; pointer-events:none; overflow:visible; }
.connectors path { fill:none; stroke:var(--accent); stroke-width:1.4; }
.focus,.lane { position:relative; }
.board h3 { margin:0 0 var(--space-3); }
.board h3 span { font-size:var(--font-size-sm); color:var(--muted); }
.focus { grid-area:focus; }
.incoming { grid-area:incoming; }
.outgoing { grid-area:outgoing; }
.outgoing h3,.outgoing .empty { text-align:end; }
.board ul,.ledger ul { margin:0; padding:0; list-style:none; }
.lane ul { display:grid; gap:var(--space-3); }
.lane li { display:grid; grid-template-columns:minmax(0,2fr) minmax(0,1fr); align-items:center; }
.outgoing li { grid-template-columns:minmax(0,1fr) minmax(0,2fr); }
.lane .edge, .lane .peer { grid-row:1; }
.incoming .peer, .outgoing .edge { grid-column:1; }
.incoming .edge, .outgoing .peer { grid-column:2; }
.edge { padding:0 4px; text-align:center; transform:translateY(calc(-50% - 5px)); font-size:var(--font-size-xs); line-height:1.2; color:var(--accent); }
.peer,.focus-card { display:grid; gap:3px; padding:var(--space-3); border:1px solid var(--line); background:var(--card); border-radius:var(--radius-md); min-width:0; }
.peer { text-decoration:none; }
.peer:hover,.peer:focus-visible { border-color:var(--accent); background:var(--accent-bg); }
.peer strong { text-decoration:underline; }
.peer small,.focus-card small,.empty { color:var(--muted); }
.peer small { font-weight:var(--font-weight-regular); }
.focus-card { border-inline-start-width:4px; border-color:var(--accent); background:var(--accent-bg); }
.more,.ledger { margin-block-start:var(--space-3); }
.ledger a { display:inline-block; min-height:30px; max-width:100%; }
.ledger summary { padding-block:8px; color:var(--accent); font-weight:var(--font-weight-semibold); cursor:pointer; }
.ledger li { margin-block-start:var(--space-2); border-block-start:1px solid var(--line); padding-block-start:var(--space-2); }
.mobile-edge { position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%); white-space:nowrap; }
@container (max-width:44rem) {
  .board { grid-template-columns:minmax(0,1fr); grid-template-areas:"focus" "incoming" "outgoing"; gap:var(--space-4); }
  .board h3 { margin-block-end:var(--space-1); }
  .outgoing h3,.outgoing .empty { text-align:start; }
  .lane li { display:block; }
  .edge,.connectors { display:none; }
  .mobile-edge { position:static; width:auto; height:auto; overflow:visible; clip-path:none; white-space:normal; }
}
</style>
