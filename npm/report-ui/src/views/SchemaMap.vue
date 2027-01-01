<script setup lang="ts">
/**
 * Understand which types can relate to one another before writing a query.
 * @pageId catalog.map
 * @audience author
 * @task understand-schema
 * @alternative entity.map - A record graph shows observed instances.
 */
import ReservedKindNote from "../components/ReservedKindNote.vue";
import RichText from "../components/RichText.vue";
import { computed, ref, watch } from "vue";
import type { CatalogReport } from "../types";
import { hrefTo, go, rememberMapFilter } from "../lib/nav";
import { kindTitle } from "../lib/kind-title";
import { sourceLabel } from "../lib/federation";
import { kindListPath, type Route } from "../lib/routes";
import { schemaDeclarations, schemaPublications } from "../lib/schema-map";
import { plural } from "../lib/words";

const props = defineProps<{ data: CatalogReport; route: Route }>();
const scope = computed(() => props.route.query?.scope);
const repositoryScope = computed(() => scope.value && props.data.sources?.[scope.value]?.repository ? scope.value : undefined);
const publications = computed(() => schemaPublications(props.data, scope.value));
const source = computed(() => {
  const requested = props.route.query?.source;
  if (requested && publications.value.includes(requested)) return requested;
  return publications.value.find(key => key === scope.value) ?? publications.value[0];
});
const kinds = computed(() => props.data.sourceKinds
  ? props.data.sourceKinds[source.value ?? ""] ?? {}
  : props.data.kinds ?? {});
const publication = computed(() => ({ ...props.data, kinds: kinds.value }));
const names = computed(() => Object.keys(kinds.value).sort((a, b) => title(a).localeCompare(title(b))));
const edges = computed(() => schemaDeclarations(kinds.value));
const selected = computed(() => props.route.query?.focus ?? props.route.kind ?? "");
const focus = computed(() => Object.hasOwn(kinds.value, selected.value) ? selected.value : "");
const term = ref(props.route.query?.q ?? "");
function updateTerm(value: string) {
  term.value = value;
  rememberMapFilter(value);
}
const limit = ref(12);
const edgeLimit = ref(12);
const sides = ["incoming", "outgoing"] as const;
const neighbors = computed(() => ({
  incoming: edges.value.filter(edge => edge.to === focus.value),
  outgoing: edges.value.filter(edge => edge.from === focus.value),
}));
const termMatches = (text: string) => text.toLowerCase().includes(term.value.trim().toLowerCase());
const matches = computed(() => names.value.filter(name => termMatches(name) || termMatches(title(name))));
const shownEdges = computed(() => edges.value.filter(edge =>
  [edge.relation, edge.from, edge.to, title(edge.from), title(edge.to)].some(termMatches)));
const fields = computed(() => Object.entries(kinds.value[focus.value]?.fields ?? {}));
watch([selected, source, () => props.route.query?.q], () => { term.value = props.route.query?.q ?? ""; limit.value = 12; edgeLimit.value = 12; });
watch(term, () => { limit.value = 12; edgeLimit.value = 12; });
function title(name: string) {
  return kindTitle(publication.value, name);
}
function path(kind?: string, publication = source.value) {
  const params = new URLSearchParams({ view: "map" });
  if (kind) params.set("focus", kind);
  if (publication) params.set("source", publication);
  if (scope.value) params.set("scope", scope.value);
  return "catalog?" + params;
}
function catalogPath(kind?: string) {
  const url = kind ? kindListPath(kind, undefined, kinds.value) : "catalog";
  const catalogScope = kind ? repositoryScope.value ?? source.value ?? scope.value : scope.value;
  return hrefTo(catalogScope ? url + "?" + new URLSearchParams({ scope: catalogScope }) : url);
}
function selectSource(event: Event) {
  go(path(undefined, (event.target as HTMLSelectElement).value));
}
</script>

<template>
  <section class="schema-map" data-focus="">
    <nav class="crumb" aria-label="Breadcrumb"><a :href="catalogPath()">Catalog</a> /
      <a v-if="selected" :href="hrefTo(path())">Schema map</a><span v-else>Schema map</span>
    </nav>
    <div class="head"><h2 tabindex="-1">{{ focus ? title(focus) : 'Schema map' }}</h2>
      <label v-if="publications.length > 1">Schema from
        <select :value="source" @change="selectSource"><option v-for="key in publications" :key="key" :value="key">{{ sourceLabel(data, key) }}</option></select>
      </label>
    </div>
    <p class="sub">{{ source ? sourceLabel(data, source) : data.portal }} · {{ plural(names.length, 'kind') }} · {{ plural(edges.length, 'visible declaration') }}</p>
    <p v-if="selected && !focus" role="status">This kind has no published definition in this schema. Choose a kind below.</p>
    <template v-if="focus">
      <p><RichText :text="kinds[focus].description || 'Declared connections to and from this kind.'" /></p>
      <ReservedKindNote :data="publication" :kind="focus" open />
      <div class="neighborhood">
        <div class="focus-node">
          <small>Selected kind</small><strong>{{ title(focus) }}</strong><code v-if="focus !== title(focus)">{{ focus }}</code>
          <a v-if="Object.hasOwn(data.catalog, focus)" :href="catalogPath(focus)">Browse records</a>
        </div>
        <div v-for="side in sides" :key="side" :class="['neighbors', side]">
          <h3>{{ side === 'incoming' ? 'Incoming' : 'Outgoing' }} <small>{{ neighbors[side].length }}</small></h3>
          <p v-if="!neighbors[side].length" class="sub">No {{ side }} declaration shown.</p>
          <div v-for="edge in neighbors[side].slice(0, edgeLimit)" :key="JSON.stringify(edge)" class="edge-node">
            <a :href="hrefTo(path(side === 'incoming' ? edge.from : edge.to))">{{ title(side === 'incoming' ? edge.from : edge.to) }}</a>
            <span>{{ title(edge.from) }} → <code>{{ edge.relation }}</code> → {{ title(edge.to) }}</span>
            <small>{{ edge.many ? 'Many targets allowed' : 'Up to one target' }} per {{ title(edge.from) }}</small>
          </div>
        </div>
      </div>
      <button v-if="sides.some(side => neighbors[side].length > edgeLimit)" type="button" @click="edgeLimit += 12">Show more declarations</button>
      <details v-if="fields.length"><summary>Fields ({{ fields.length }})</summary>
        <dl class="field-list"><div v-for="[name, field] in fields" :key="name"><dt>{{ name }}</dt><dd>{{ field.type }}<template v-if="field.description"> · {{ field.description }}</template></dd></div></dl>
      </details>
      <a :href="hrefTo(path())">Explore all kinds and declarations</a>
    </template>
    <template v-else>
      <p>Follow a declaration from its source kind to its target. Select either kind to inspect its neighborhood.</p>
      <label class="finder">Find a kind or relation <input :value="term" type="search" placeholder="Name or relation" @input="updateTerm(($event.target as HTMLInputElement).value)" /></label>
      <h3>Declared relationships</h3>
      <p v-if="!edges.length" class="sub">This snapshot shows no relationship declarations for this schema. Record pages may still contain observed connections.</p>
      <p v-else-if="!shownEdges.length" role="status">No declarations match your search.</p>
      <ul v-else class="declarations">
        <li v-for="edge in shownEdges.slice(0, edgeLimit)" :key="JSON.stringify(edge)">
          <a :href="hrefTo(path(edge.from))">{{ title(edge.from) }}</a>
          <span class="predicate"><b>{{ edge.relation }}</b> <span aria-hidden="true">→</span><small>{{ edge.many ? 'Many targets allowed' : 'Up to one target' }} per source</small></span>
          <a :href="hrefTo(path(edge.to))">{{ title(edge.to) }}</a>
        </li>
      </ul>
      <button v-if="shownEdges.length > edgeLimit" type="button" @click="edgeLimit += 12">Show more declarations ({{ shownEdges.length - edgeLimit }} remaining)</button>
      <h3>Kind index</h3>
      <p v-if="!matches.length" role="status">{{ names.length ? 'No kinds match your search.' : 'This snapshot contains no kind definitions.' }}</p>
      <ul v-else class="kind-index"><li v-for="name in matches.slice(0, limit)" :key="name"><a :href="hrefTo(path(name))">{{ title(name) }}</a></li></ul>
      <button v-if="matches.length > limit" type="button" @click="limit += 12">Show more kinds ({{ matches.length - limit }} remaining)</button>
    </template>
  </section>
</template>

<style scoped>
.schema-map { overflow-wrap: anywhere; }
.schema-map h3 { margin-block: 1.3rem .5rem; }
.schema-map a, .schema-map summary { display: inline-flex; align-items: center; min-height: 28px; }
.schema-map label { display: flex; flex-wrap: wrap; align-items: center; gap: .6rem; }
.schema-map input, .schema-map select { max-width: 100%; }
.neighborhood { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); grid-template-areas: "incoming focus outgoing"; align-items: center; gap: 1.5rem; margin: 1rem 0; padding: 1.2rem; border: 1px solid var(--line); border-radius: .7rem; background: var(--card); }
.neighbors.incoming { grid-area: incoming; }
.neighbors.outgoing { grid-area: outgoing; }
.focus-node, .edge-node { display: grid; gap: .25rem; padding: .8rem; border: 1px solid var(--line); border-radius: .45rem; }
.focus-node { grid-area: focus; border-color: var(--accent); border-inline-start-width: 4px; background: color-mix(in srgb, var(--accent) 9%, var(--card)); }
.focus-node strong { font-size: 1.2rem; }
.edge-node { position: relative; margin-block: .55rem; }
.edge-node::after { content: ""; width: 1.5rem; position: absolute; top: 50%; border-top: 2px solid var(--line); }
.incoming .edge-node::after { left: 100%; }
.outgoing .edge-node::after { right: 100%; }
.predicate { color: var(--accent); }
.schema-map small { color: var(--muted); }
.schema-map details { margin-block: 1rem; }
.field-list dd { margin-inline-start: 1rem; color: var(--muted); }
.declarations, .kind-index { padding: 0; list-style: none; }
.declarations li { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) minmax(0, 1fr); align-items: center; gap: .75rem; padding: .65rem; border-bottom: 1px solid var(--line); }
.predicate small { display: block; }
.kind-index { display: flex; gap: .4rem; flex-wrap: wrap; }
.kind-index a { border: 1px solid var(--line); border-radius: .35rem; padding: .15rem .65rem; }
@media (max-width: 720px) {
  .neighborhood { grid-template-columns: minmax(0, 1fr); grid-template-areas: "focus" "incoming" "outgoing"; gap: .3rem; }
  .edge-node::after { display: none; }
  .declarations li { grid-template-columns: 1fr; gap: .1rem; }
}
</style>
