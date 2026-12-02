<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import CascadeSelect from "@seikika/ui/components/CascadeSelect.vue";
import type { CascadeNode } from "@seikika/ui/cascade-select";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import RelationTable from "@seikika/ui/components/RelationTable.vue";
import type { RelationRow } from "@seikika/ui/relations";
import type { CatalogReport } from "./types";
import { relationHierarchy } from "@seikika/ui/hierarchy";
import { catalogEntityPath, type Route } from "./lib/routes";
import { catalogColumns, catalogRowKey, catalogRows } from "./lib/catalog-grid";
import { dimensions, explorerEntries, filterChoices, groupKey, groupValue, lineage, reviewHistory } from "./lib/explore";
import { entitySourceKeys } from "./lib/federation";

const props = defineProps<{ data: CatalogReport; scoped: CatalogReport; route: Route; scope: string; storageKey: string }>();
const emit = defineEmits<{ scope: [key: string] }>();
const open = ref(false);
const mode = ref<"map" | "entities" | "relationships">("map");
const search = ref("");
const kind = ref("");
const relation = ref("");
const reverse = ref(false);
const groups = ref<string[]>(["kind"]);
const columnOrder = ref<string[]>([]);
const columnVisibility = ref<Record<string, boolean>>({});
const pinnedColumns = ref<string[]>(["name"]);
const filters = ref<{ field: string; value: string; key?: string }[]>([]);
const filterSelection = ref<string[][]>([]);
const thisPage = ref(false);
function reset() {
  thisPage.value = false; filters.value = []; filterSelection.value = []; search.value = ""; kind.value = "";
  groups.value = ["kind"]; columnOrder.value = []; columnVisibility.value = {}; pinnedColumns.value = ["name"];
  relation.value = ""; reverse.value = false;
}
watch(() => props.storageKey, key => {
  reset(); open.value = false; mode.value = props.data.sources ? "map" : "entities";
  try {
    const saved = JSON.parse(localStorage.getItem(key + ".view") || "null");
    if (saved && typeof saved === "object") {
      if (Array.isArray(saved.groups)) groups.value = [...new Set<string>(saved.groups.filter((x: unknown) => typeof x === "string"))];
      if (Array.isArray(saved.columnOrder)) columnOrder.value = saved.columnOrder.filter((id: unknown) => typeof id === "string");
      if (saved.columnVisibility && typeof saved.columnVisibility === "object") columnVisibility.value = Object.fromEntries(Object.entries(saved.columnVisibility).filter((entry): entry is [string, boolean] => typeof entry[0] === "string" && typeof entry[1] === "boolean"));
      if (Array.isArray(saved.pinned)) pinnedColumns.value = saved.pinned.filter((id: unknown) => typeof id === "string");
      if (Array.isArray(saved.filters)) filters.value = saved.filters.filter((f: { field?: unknown; value?: unknown } | null) =>
        f && typeof f.field === "string" && typeof f.value === "string");
      if (typeof saved.kind === "string") kind.value = saved.kind;
      if (typeof saved.search === "string") search.value = saved.search;
      open.value = saved.open === true; mode.value = ["relationships", "entities"].includes(saved.mode) ? saved.mode : "map";
      relation.value = typeof saved.relation === "string" ? saved.relation : ""; reverse.value = saved.reverse === true;
    }
  } catch { /* Storage is optional in offline and restricted browsers. */ }
}, { immediate: true });
watch([groups, kind, search, mode, open, relation, reverse, filters, columnOrder, columnVisibility, pinnedColumns], () => {
  try { localStorage.setItem(props.storageKey + ".view", JSON.stringify({
    groups: groups.value, kind: kind.value, search: search.value, mode: mode.value, open: open.value,
    filters: filters.value, relation: relation.value, reverse: reverse.value,
    columnOrder: columnOrder.value, columnVisibility: columnVisibility.value, pinned: pinnedColumns.value,
  })); } catch { /* Memory still works. */ }
});
const item = computed(() => props.route.catalogId || props.route.id || props.route.scorecard || props.route.name);
const origins = computed(() => {
  const id = item.value;
  if (!id) return [];
  const sources = entitySourceKeys(props.data, id);
  return sources.length ? sources : [props.data.itemSources?.[id] ?? "local"];
});
const sources = computed(() => props.data.sources ?? { local: { title: props.data.portal, local: true } });
const crumb = (key: string) => lineage(props.data, key).map(k => sources.value[k]?.name || sources.value[k]?.title).join(" › ") || props.data.portal;
const scopeHref = (key: string) => "#catalog?" + new URLSearchParams({ scope: key });
const map = computed(() => {
  const rows = new Map<string, RelationRow>();
  const roots: RelationRow[] = [];
  for (const [key, source] of Object.entries(sources.value)) rows.set(key, {
    key, label: source.name || source.title, href: scopeHref(key),
    context: source.error || (source.repository ? "Inventory" : undefined), children: [],
  });
  for (const [key, source] of Object.entries(sources.value)) {
    const parent = source.parent && rows.get(source.parent);
    (parent ? parent.children! : roots).push(rows.get(key)!);
  }
  return roots;
});
const entries = computed(() => explorerEntries(props.scoped));
const pageMembers = computed(() => {
  const { mode, name, kind, scorecard } = props.route;
  const d = props.data;
  if (mode === "catalog" && kind) return new Set(d.catalog[kind] ?? []);
  if ((mode === "scorecard" || mode === "rule") && (name || scorecard)) return new Set(Object.keys(d.scores[name || scorecard!] ?? {}));
  if (mode === "campaign" && name) return new Set(Object.keys(d.campaigns?.[name]?.entities ?? {}));
  if (mode === "tracks" && name) return new Set(Object.entries(d.scorecards).filter(([,card]) => card.track === name)
    .flatMap(([id]) => Object.keys(d.scores[id] ?? {})));
  if (mode === "compare" && name && d.comparisons?.[name]) {
    const comparison = d.comparisons[name];
    return new Set([comparison.subject, ...comparison.peers]);
  }
});
const matching = computed(() => {
  const text = (props.route.mode === "search" ? [props.route.query?.q, search.value] : [search.value])
    .filter(Boolean).map(value => value!.toLowerCase());
  return entries.value.filter(e => (!thisPage.value || !pageMembers.value || pageMembers.value.has(e.id)) && (!kind.value || e.kind === kind.value) &&
    text.every(q => [e.id, e.label, e.kind, sources.value[e.source]?.title].some(v => v?.toLowerCase().includes(q))));
});
// Old saved views stored display names. Resolve only unambiguous identities.
const activeFilters = computed(() => filters.value.map(filter => {
  if (filter.key !== undefined) return filter;
  const identities = new Set(entries.value.filter(entry =>
    groupValue(props.scoped, entry, filter.field) === filter.value).map(entry =>
      groupKey(props.scoped, entry, filter.field)));
  return { ...filter, key: identities.size === 1 ? [...identities][0] : undefined };
}));
const list = computed(() => matching.value.filter(entry => activeFilters.value.every(filter =>
  groupKey(props.scoped, entry, filter.field) === filter.key)));
const options = computed(() => dimensions(entries.value));
const filterNodes = computed<CascadeNode[]>(() => {
  const taken = new Set(filters.value.map(filter => filter.field));
  return options.value.filter(([key]) => !taken.has(key)).map(([key, title]) => {
    const choices = filterChoices(props.scoped, list.value, key);
    return {
      label: title,
      value: key,
      disabled: choices.length === 0,
      children: choices.map(choice => ({ label: choice.label, value: choice.key })),
    };
  });
});
function addCascadeFilter(paths: string[][]) {
  const path = paths[0];
  if (!path || path.length < 2) return;
  const [field, key] = path;
  const choice = filterChoices(props.scoped, list.value, field).find(option => option.key === key);
  if (!choice || filters.value.some(filter => filter.field === field)) return;
  filters.value = [...filters.value, { field, key, value: choice.label }];
  // Show the path, then clear it. A controlled value that stays [] does not reset the machine.
  filterSelection.value = [path];
  nextTick(() => { filterSelection.value = []; });
}
const history = computed(() => reviewHistory(props.scoped));
const relations = computed(() => [...new Set(entries.value.flatMap(entry => Object.keys(entry.relations)))].sort());
const selectedRelation = computed(() => relations.value.includes(relation.value) ? relation.value : relations.value[0]);
const relationshipRows = computed(() => {
  const nodes = entries.value.map(entry => ({ id: entry.id, label: entry.label, href: "#" + catalogEntityPath(props.data, entry.id) }));
  const edges = entries.value.flatMap(entry => (entry.relations[selectedRelation.value] ?? []).map(other =>
    reverse.value ? { parent: entry.id, child: other } : { parent: other, child: entry.id }));
  return relationHierarchy(nodes, edges);
});
const hasObservations = computed(() => list.value.some(entry => history.value.bins.has(entry.id)));
const gridColumns = computed(() => catalogColumns(entries.value, hasObservations.value
  ? "Assessments · 7 days through " + history.value.end + " UTC" : undefined));
const gridRows = computed(() => catalogRows(props.scoped, list.value, history.value.bins));
const kinds = computed(() => Object.keys(props.scoped.catalog).filter(k => props.scoped.catalog[k].length).sort());
function addGroup(event: Event) {
  const select = event.target as HTMLSelectElement;
  if (select.value) groups.value = [...groups.value, select.value];
  select.value = "";
}
function moveEarlier(index: number) {
  const ordered = [...groups.value];
  [ordered[index - 1], ordered[index]] = [ordered[index], ordered[index - 1]];
  groups.value = ordered;
}
function browse() { open.value = true; mode.value = "entities"; }
watch(() => props.route.mode, current => { if (current === "search" && props.data.sources) browse(); }, { immediate: true });
</script>
<template>
  <nav class="federation-explorer" aria-label="Federation explorer">
    <div class="explorer-bar">
      <button type="button" class="explorer-title" :aria-expanded="open" @click="open = !open">
        <span aria-hidden="true">▦</span> Explore {{ data.sources ? 'federation' : 'catalog' }} <span aria-hidden="true">{{ open ? '▴' : '▾' }}</span>
      </button>
      <button v-if="pageMembers?.size" type="button" class="page-entities" @click="thisPage = true; browse()">Explore entities on this page</button>
      <span v-if="origins.length" class="origin"><span class="sub">Source</span>
        <a v-for="key in origins" :key="key" :href="scopeHref(key)">{{ crumb(key) }}</a>
      </span>
      <label v-if="data.sources" class="scope">Scope
        <select :value="scope" aria-label="Federation scope" @change="emit('scope', ($event.target as HTMLSelectElement).value)">
          <option value="">Whole federation</option>
          <option v-for="(source, key) in sources" :key="key" :value="key">{{ source.title }}{{ source.local ? ' (local)' : '' }}</option>
        </select>
      </label>
    </div>
    <div v-if="open" class="explorer-panel">
      <div class="explorer-switch">
        <button type="button" :aria-pressed="mode === 'map'" @click="mode = 'map'">Source map</button>
        <button type="button" :aria-pressed="mode === 'entities'" @click="browse">Browse entities</button>
        <button type="button" :aria-pressed="mode === 'relationships'" @click="mode = 'relationships'">Relationships</button>
      </div>
      <RelationTable v-if="mode === 'map'" :rows="map" caption="Publication hierarchy" expand-roots />
      <template v-else-if="mode === 'relationships'">
        <div v-if="relations.length" class="explorer-filters">
          <label>Relationship <select :value="selectedRelation" @change="relation = ($event.target as HTMLSelectElement).value">
            <option v-for="r in relations" :key="r">{{ r }}</option></select></label>
          <label>Read from <select v-model="reverse"><option :value="false">Target to source</option><option :value="true">Source to target</option></select></label>
        </div>
        <RelationTable v-if="relationshipRows.length" :key="selectedRelation + String(reverse)" :rows="relationshipRows"
          :caption="selectedRelation + ' relationships'" count-label="Direct connections" expand-roots />
        <p v-else role="status">No linked entities for this relationship in the selected scope.</p>
      </template>
      <template v-else>
        <label v-if="pageMembers" class="page-members"><input v-model="thisPage" type="checkbox" /> Limit to entities on this page</label>
        <div class="explorer-filters">
          <label>Find in view <input v-model="search" type="search" /></label>
          <label>Kind <select v-model="kind"><option value="">All kinds</option><option v-for="k in kinds" :key="k">{{ k }}</option></select></label>
          <CascadeSelect label="Filter by" placeholder="Choose a property" :nodes="filterNodes" :model-value="filterSelection" @update:model-value="addCascadeFilter" />
          <label>Group by <select aria-label="Add grouping" @change="addGroup"><option value="">Add property…</option>
            <option v-for="[key, title] in options.filter(([key]) => !groups.includes(key))" :key="key" :value="key">{{ title }}</option>
          </select></label>
          <button type="button" class="reset-view" @click="reset">Reset view</button>
        </div>
        <div v-if="filters.length" class="explorer-groups" aria-label="Property filters">
          <button v-for="f in filters" :key="f.field" type="button" :aria-label="'Remove filter ' + f.field"
            @click="filters = filters.filter(other => other.field !== f.field)">{{ options.find(o => o[0] === f.field)?.[1] ?? f.field }} = {{ f.value }} ×</button>
        </div>
        <p v-if="activeFilters.some(filter => filter.key === undefined)" role="status">
          A saved filter has no unique match in this scope. Remove it and choose a value.
        </p>
        <div v-if="groups.length" class="explorer-groups" aria-label="Grouping order">
          <span v-for="(g, index) in groups" :key="g">
          <button v-if="index > 0" type="button" :aria-label="'Move ' + g + ' earlier'" @click="moveEarlier(index)">←</button>
          <button type="button" :aria-label="'Remove grouping ' + (options.find(o => o[0] === g)?.[1] ?? g)"
            @click="groups = groups.filter(x => x !== g)">{{ options.find(o => o[0] === g)?.[1] ?? g }} ×</button></span>
        </div>
        <DataGrid v-if="list.length" :columns="gridColumns" :rows="gridRows" :row-key="catalogRowKey"
          :caption="list.length.toLocaleString() + ' matching entities'" v-model:grouping="groups"
          v-model:column-order="columnOrder" v-model:column-visibility="columnVisibility" v-model:pinned="pinnedColumns" />
        <p v-else role="status">No entities match this view.</p>
      </template>
    </div>
  </nav>
</template>
<style scoped>
.federation-explorer { background:var(--card); border:1px solid var(--line); border-radius:.6rem; margin:.65rem 0; }
.explorer-bar,.explorer-filters,.explorer-switch,.explorer-groups,.origin { display:flex; flex-wrap:wrap; align-items:center; gap:.5rem .75rem; }
.explorer-bar,.explorer-panel { padding:.6rem .85rem; }
.explorer-panel { border-top:1px solid var(--line); min-width:0; }
button,input,select { font:inherit; max-width:100%; }
.explorer-title,.explorer-switch button,.explorer-groups button,.page-entities,.reset-view {
  color:var(--accent); background:var(--accent-bg); border:1px solid transparent; border-radius:.35rem;
  padding:.3rem .6rem; cursor:pointer; line-height:1.35;
}
.explorer-title { font-weight:650; }
.explorer-switch { border-bottom:1px solid var(--line); gap:.25rem; margin-block-end:.65rem; }
.explorer-switch button { background:transparent; border-radius:.25rem .25rem 0 0; padding:.45rem .7rem; }
.explorer-switch button[aria-pressed=true] { box-shadow:inset 0 -2px var(--accent); background:var(--accent-bg); }
.page-entities,.reset-view { background:var(--card); border-color:var(--line); }
.origin { font-size:.9em; overflow-wrap:anywhere; } .scope { margin-inline-start:auto; }
.scope select { max-width:min(24rem,65vw); }
.explorer-filters { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,9rem),1fr)); align-items:end; margin-block:.65rem; }
.explorer-filters label { display:grid; gap:.2rem; color:var(--muted); font-size:.9em; min-width:0; }
.explorer-filters select,.explorer-filters input,.scope select {
  box-sizing:border-box; color:var(--fg); background:var(--card); border:1px solid var(--line);
  border-radius:.35rem; padding:.35rem .45rem; margin:0; height:2.25rem; font-size:1rem;
}
.explorer-filters select,.explorer-filters input { width:100%; }
.reset-view { justify-self:start; height:2.25rem; }
.explorer-groups { margin-block:.5rem; }
@media (max-width:540px) {
  .explorer-filters { grid-template-columns:repeat(2,minmax(0,1fr)); }
  .scope { margin-inline-start:0; }
  .explorer-switch { gap:.1rem; }
  .explorer-switch button { font-size:.9em; padding:.4rem .45rem; }
}
</style>
