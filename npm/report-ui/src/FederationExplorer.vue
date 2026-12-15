<script setup lang="ts">
import { hrefTo } from "./lib/nav";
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
import { commitCascadeFilter, describeFilter, OPERATORS, operatorsFor, parseOperand, passesFilter, type FilterOp, type PropertyFilter } from "./lib/cascade-filter";
import { dimensions, dimensionType, explorerEntries, filterChoices, groupKey, groupValue, pageMembersOf, rawValue, reviewHistory } from "./lib/explore";

const props = defineProps<{ data: CatalogReport; scoped: CatalogReport; route: Route; storageKey: string }>();
const mode = ref<"map" | "entities" | "relationships">("map");
const search = ref("");
const kind = ref("");
const relation = ref("");
const reverse = ref(false);
const groups = ref<string[]>(["kind"]);
const columnOrder = ref<string[]>([]);
const columnVisibility = ref<Record<string, boolean>>({});
const pinnedColumns = ref<string[]>(["name"]);
const filters = ref<PropertyFilter[]>([]);
const operand = ref<{ field: string; op: FilterOp; input: string; error: string } | null>(null);
const filterSelection = ref<string[][]>([]);
const thisPage = ref(false);
function reset() {
  thisPage.value = false; filters.value = []; filterSelection.value = []; search.value = ""; kind.value = "";
  groups.value = ["kind"]; columnOrder.value = []; columnVisibility.value = {}; pinnedColumns.value = ["name"];
  relation.value = ""; reverse.value = false; operand.value = null;
}
watch(() => props.storageKey, key => {
  reset(); mode.value = props.data.sources ? "map" : "entities";
  try {
    const saved = JSON.parse(localStorage.getItem(key + ".view") || "null");
    if (saved && typeof saved === "object") {
      if (Array.isArray(saved.groups)) groups.value = [...new Set<string>(saved.groups.filter((x: unknown) => typeof x === "string"))];
      if (Array.isArray(saved.columnOrder)) columnOrder.value = saved.columnOrder.filter((id: unknown) => typeof id === "string");
      if (saved.columnVisibility && typeof saved.columnVisibility === "object") columnVisibility.value = Object.fromEntries(Object.entries(saved.columnVisibility).filter((entry): entry is [string, boolean] => typeof entry[0] === "string" && typeof entry[1] === "boolean"));
      if (Array.isArray(saved.pinned)) pinnedColumns.value = saved.pinned.filter((id: unknown) => typeof id === "string");
      // A filter saved by a later version, or edited by hand, with an operator this one lacks is dropped.
      if (Array.isArray(saved.filters)) filters.value = saved.filters.filter((f: { field?: unknown; value?: unknown; op?: unknown } | null) =>
        f && typeof f.field === "string" && typeof f.value === "string" && (f.op === undefined || (typeof f.op === "string" && Object.hasOwn(OPERATORS, f.op))));
      if (typeof saved.kind === "string") kind.value = saved.kind;
      mode.value = ["relationships", "entities"].includes(saved.mode) ? saved.mode : "map";
      relation.value = typeof saved.relation === "string" ? saved.relation : ""; reverse.value = saved.reverse === true;
      // Older views included private search text. Discard it even if no layout changes follow.
      if (Object.hasOwn(saved, "search")) {
        delete saved.search;
        localStorage.setItem(key + ".view", JSON.stringify(saved));
      }
    }
  } catch { /* Storage is optional in offline and restricted browsers. */ }
}, { immediate: true });
watch([groups, kind, mode, relation, reverse, filters, columnOrder, columnVisibility, pinnedColumns], () => {
  try { localStorage.setItem(props.storageKey + ".view", JSON.stringify({
    groups: groups.value, kind: kind.value, mode: mode.value,
    filters: filters.value, relation: relation.value, reverse: reverse.value,
    columnOrder: columnOrder.value, columnVisibility: columnVisibility.value, pinned: pinnedColumns.value,
  })); } catch { /* Memory still works. */ }
});
const sources = computed(() => props.data.sources ?? { local: { title: props.data.portal, local: true } });
const scopeHref = (key: string) => hrefTo("catalog?" + new URLSearchParams({ scope: key }));
const map = computed(() => {
  const rows = new Map<string, RelationRow>();
  const roots: RelationRow[] = [];
  const catalogSources = Object.entries(sources.value).filter(([, source]) => source.standardRole !== "issuer");
  for (const [key, source] of catalogSources) rows.set(key, {
    key, label: source.name || source.title, href: scopeHref(key),
    context: source.error || (source.repository ? "Inventory" : undefined), children: [],
  });
  for (const [key, source] of catalogSources) {
    const parent = source.parent && rows.get(source.parent);
    (parent ? parent.children! : roots).push(rows.get(key)!);
  }
  return roots;
});
const entries = computed(() => explorerEntries(props.scoped));
const pageMembers = computed(() => pageMembersOf(props.data, props.route));
const matching = computed(() => {
  const text = (props.route.mode === "search" ? [props.route.query?.q, search.value] : [search.value])
    .filter(Boolean).map(value => value!.toLowerCase());
  return entries.value.filter(e => (!thisPage.value || !pageMembers.value || pageMembers.value.has(e.id)) && (!kind.value || e.kind === kind.value) &&
    text.every(q => [e.id, e.label, e.kind, sources.value[e.source]?.title].some(v => v?.toLowerCase().includes(q))));
});
// Old saved views stored display names. Resolve only unambiguous identities.
const activeFilters = computed(() => filters.value.map(filter => {
  if (filter.key !== undefined || (filter.op && filter.op !== "eq" && filter.op !== "ne")) return filter;
  const identities = new Set(entries.value.filter(entry =>
    groupValue(props.scoped, entry, filter.field) === filter.value).map(entry =>
      groupKey(props.scoped, entry, filter.field)));
  return { ...filter, key: identities.size === 1 ? [...identities][0] : undefined };
}));
const list = computed(() => matching.value.filter(entry => activeFilters.value.every(filter =>
  passesFilter(filter, groupKey(props.scoped, entry, filter.field), groupValue(props.scoped, entry, filter.field), rawValue(entry, filter.field)))));
const unresolved = computed(() => activeFilters.value.some(filter => (!filter.op || filter.op === "eq" || filter.op === "ne") && filter.key === undefined));
const titleOf = (field: string) => options.value.find(o => o[0] === field)?.[1] ?? field;
const options = computed(() => dimensions(entries.value));
const filterNodes = computed<CascadeNode[]>(() => {
  const taken = new Set(filters.value.map(filter => filter.field));
  return options.value.filter(([key]) => !taken.has(key)).map(([key, title]) => {
    const choices = filterChoices(props.scoped, list.value, key);
    const values = choices.map(choice => ({ label: choice.label, value: choice.key }));
    return {
      label: title,
      value: key,
      disabled: choices.length === 0,
      children: operatorsFor(dimensionType(entries.value, key)).map(op => OPERATORS[op].needsInput
        ? { label: OPERATORS[op].label, value: op }
        : { label: OPERATORS[op].label, value: op, children: values }),
    };
  });
});
const operandInput = ref<HTMLInputElement>();
function addOperand() {
  const pending = operand.value;
  if (!pending) return;
  const parsed = parseOperand(dimensionType(entries.value, pending.field), pending.op, pending.input);
  if (!parsed.ok) { pending.error = parsed.error; return; }
  filters.value = [...filters.value.filter(f => f.field !== pending.field), { field: pending.field, value: parsed.value, op: pending.op }];
  operand.value = null;
}
function addCascadeFilter(paths: string[][]) {
  // Show the path, then clear it. A controlled value that stays [] does not reset the machine.
  commitCascadeFilter(
    filters.value,
    paths,
    (field, key) => filterChoices(props.scoped, list.value, field).find(option => option.key === key),
    next => { filters.value = next; },
    selection => { filterSelection.value = selection; },
    nextTick,
    (field, op) => { operand.value = { field, op, input: "", error: "" }; void nextTick(() => operandInput.value?.focus()); },
  );
}
const history = computed(() => reviewHistory(props.scoped));
const relations = computed(() => [...new Set(entries.value.flatMap(entry => Object.keys(entry.relations)))].sort());
const selectedRelation = computed(() => relations.value.includes(relation.value) ? relation.value : relations.value[0]);
const relationshipRows = computed(() => {
  const nodes = entries.value.map(entry => ({ id: entry.id, label: entry.label, href: hrefTo(catalogEntityPath(props.data, entry.id)) }));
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
/** Open the entity grid, optionally limited to the entities the current page lists. */
function browse(onPage = false) { mode.value = "entities"; thisPage.value = onPage && Boolean(pageMembers.value?.size); }
defineExpose({ browse });
</script>
<template>
  <div class="federation-explorer">
    <div class="explorer-panel">
      <div class="explorer-switch">
        <button type="button" :aria-pressed="mode === 'map'" @click="mode = 'map'">Source map</button>
        <button type="button" :aria-pressed="mode === 'entities'" @click="browse(thisPage)">Browse entities</button>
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
          <label>Find in view <input v-model="search" type="search" autocomplete="off" /></label>
          <label>Kind <select v-model="kind"><option value="">All kinds</option><option v-for="k in kinds" :key="k">{{ k }}</option></select></label>
          <CascadeSelect label="Filter by" placeholder="Choose a property" :nodes="filterNodes" :model-value="filterSelection" @update:model-value="addCascadeFilter" />
          <label>Group by <select aria-label="Add grouping" @change="addGroup"><option value="">Add property…</option>
            <option v-for="[key, title] in options.filter(([key]) => !groups.includes(key))" :key="key" :value="key">{{ title }}</option>
          </select></label>
          <button type="button" class="reset-view" @click="reset">Reset view</button>
        </div>
        <form v-if="operand" class="explorer-operand" @submit.prevent="addOperand">
          <label :for="'operand-' + operand.field">{{ titleOf(operand.field) }} {{ OPERATORS[operand.op].symbol }}</label>
          <!-- Numbers stay text with a decimal keypad: v-model on type="number" casts the value to a number. Keyed so one form never reuses another operator's input. -->
          <input :id="'operand-' + operand.field" :key="operand.field + ':' + operand.op" ref="operandInput" v-model="operand.input" class="sk-input"
            :type="operand.op === 'before' || operand.op === 'after' ? 'date' : 'text'"
            :inputmode="operand.op === 'gt' || operand.op === 'lt' ? 'decimal' : undefined" :aria-invalid="operand.error ? 'true' : undefined" :aria-describedby="operand.error ? 'operand-error' : undefined" />
          <button type="submit" class="sk-button" data-size="sm" data-variant="primary">Add filter</button>
          <button type="button" class="sk-button" data-size="sm" data-variant="ghost" @click="operand = null">Cancel</button>
          <p v-if="operand.error" id="operand-error" class="explorer-operand-error">{{ operand.error }}</p>
        </form>
        <div v-if="filters.length" class="explorer-groups" aria-label="Property filters">
          <button v-for="f in filters" :key="f.field" type="button" class="explorer-chip" :aria-label="'Remove filter ' + f.field"
            @click="filters = filters.filter(other => other.field !== f.field)">{{ describeFilter(f, titleOf(f.field)) }} <span aria-hidden="true">×</span></button>
        </div>
        <p v-if="unresolved" role="status">
          A saved filter has no unique match in this scope. Remove it and choose a value.
        </p>
        <div v-if="groups.length" class="explorer-groups" aria-label="Grouping order">
          <span v-for="(g, index) in groups" :key="g">
          <button v-if="index > 0" type="button" :aria-label="'Move ' + g + ' earlier'" @click="moveEarlier(index)">←</button>
          <button type="button" :aria-label="'Remove grouping ' + (options.find(o => o[0] === g)?.[1] ?? g)"
            @click="groups = groups.filter(x => x !== g)">{{ options.find(o => o[0] === g)?.[1] ?? g }} ×</button></span>
        </div>
        <p v-if="list.length" class="explorer-hint">Scroll across for more columns. Use Columns to show, hide or unpin them.</p>
        <DataGrid v-if="list.length" :columns="gridColumns" :rows="gridRows" :row-key="catalogRowKey"
          :caption="list.length.toLocaleString() + ' matching entities'" v-model:grouping="groups"
          v-model:column-order="columnOrder" v-model:column-visibility="columnVisibility" v-model:pinned="pinnedColumns" />
        <p v-else role="status">No entities match this view.</p>
      </template>
    </div>
  </div>
</template>
<style scoped>
.federation-explorer { min-width: 0; }
.explorer-filters,.explorer-switch,.explorer-groups { display:flex; flex-wrap:wrap; align-items:center; gap:var(--space-2) var(--space-3); }
.explorer-panel { min-width:0; }
button,input,select { font:inherit; max-width:100%; }
.explorer-switch button,.explorer-groups button,.reset-view {
  color:var(--accent); background:var(--accent-bg); border:1px solid transparent; border-radius:var(--radius-md);
  padding:.3rem .6rem; cursor:pointer; line-height:1.35; min-height:28px;
}
.explorer-switch { border-bottom:1px solid var(--line); gap:var(--space-1); margin-block-end:var(--space-4); }
.explorer-switch button { color:var(--muted); background:transparent; border-radius:var(--radius-md) var(--radius-md) 0 0; padding:.5rem .8rem; font-weight:var(--font-weight-semibold); }
.explorer-switch button:hover { color:var(--fg); background:var(--tint); }
.explorer-switch button[aria-pressed=true] { color:var(--fg); box-shadow:inset 0 -2px var(--brand); background:transparent; }
.explorer-groups .explorer-chip { color:var(--fg); background:var(--tint); border-color:var(--line); }
.explorer-groups .explorer-chip:hover { border-color:var(--line-strong); }
.reset-view { color:var(--fg); background:var(--card); border-color:var(--line-strong); }
.explorer-filters { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,10rem),1fr)); align-items:end; margin-block:var(--space-3); }
.explorer-filters label { display:grid; gap:.2rem; color:var(--muted); font-size:var(--font-size-sm); min-width:0; }
.explorer-filters select,.explorer-filters input {
  box-sizing:border-box; color:var(--fg); background:var(--card); border:1px solid var(--line-strong);
  border-radius:var(--radius-md); padding:.35rem .5rem; margin:0; height:2.25rem; font-size:1rem; width:100%;
}
.reset-view { justify-self:start; height:2.25rem; }
.explorer-groups { margin-block:var(--space-2); }
.explorer-operand { display:flex; flex-wrap:wrap; align-items:center; gap:var(--space-2); margin-block:var(--space-2); padding:var(--space-3); border:1px solid var(--line); border-radius:var(--radius-md); background:var(--tint); }
.explorer-operand label { font-weight:var(--font-weight-semibold); font-size:var(--font-size-sm); }
.explorer-operand .sk-input { width:auto; flex:1 1 10rem; max-width:18rem; }
.explorer-operand-error { flex-basis:100%; margin:0; color:var(--fail); font-size:var(--font-size-sm); }
.page-members { display:flex; align-items:center; gap:var(--space-2); font-size:var(--font-size-sm); }
.explorer-hint { display:none; }
@media (max-width:540px) {
  .explorer-hint { display:block; font-size:.9rem; margin-block:.6rem; color:var(--muted); }
  .explorer-filters { grid-template-columns:repeat(2,minmax(0,1fr)); }
  .explorer-switch { gap:.1rem; }
  .explorer-switch button { font-size:.9em; padding:.4rem .45rem; }
}
</style>
