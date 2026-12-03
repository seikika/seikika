<script setup lang="ts">
/**
 * A kind's entities in a federated report: each row says which source it came from, and the list can be
 * filtered by name and source and grouped by source. The filters stay in the address.
 */
import { hrefTo, currentRoute, replaceRoute } from "../lib/nav";
import { computed, reactive, ref, watch } from "vue";
import { entitySourceKeys, sourceLabel } from "../lib/federation";
import { enc } from "../lib/href";
import { kindCount, kindDescription } from "../lib/kinds";
import { title } from "../lib/rings";
import type { Query } from "../lib/routes";
import { fmt } from "../lib/words";
import type { CatalogReport } from "../types";
import CatalogFederatedRow from "./CatalogFederatedRow.vue";

const props = defineProps<{ data: CatalogReport; kind: string; query: Query; catalogIds?: ReadonlySet<string> }>();

const D = computed(() => props.data);
const ids = computed(() => D.value.catalog[props.kind] ?? []);
const sourcesById = computed(() => new Map(ids.value.map(id => [id, entitySourceKeys(D.value, id)])));
const sources = computed(() => [...new Set([...sourcesById.value.values()].flat())]);
const repositoriesOnly = computed(() => sources.value.length > 0 && sources.value.every(key => D.value.sources?.[key]?.repository));
const attribution = (id: string) => sourcesById.value.get(id)!.map(key => sourceLabel(D.value, key)).join(" · ");
const kindCards = computed(() => Object.keys(D.value.scorecards).filter(name => D.value.scorecards[name].kind === props.kind));
const standard = computed(() => kindCards.value.length === 1 ? kindCards.value[0] : undefined);
const coverage = computed(() => {
  const name = standard.value;
  if (!name) return "";
  const tally = new Map<string, number>();
  for (const id of ids.value) {
    const level = typeof D.value.entities?.[id]?.fields.auditError === "string" ? "skipped"
      : D.value.scores[name]?.[id]?.level ?? "skipped";
    tally.set(level, (tally.get(level) ?? 0) + 1);
  }
  const levels = D.value.scorecards[name].levels;
  return ["none", ...levels, "skipped"].filter(level => tally.has(level)).map(level => fmt(tally.get(level)) + " "
    + (level === "none" ? "below " + (levels[0] ?? "the first level") : level === "skipped" ? "not scored" : level)).join(" · ");
});

const pageSize = 40;
const search = ref(props.query.q ?? "");
const group = ref(props.query.group === "repository" ? "repository" : "");
const picked = ref(props.query.source ?? "");
// A select set to a value none of its options has shows nothing and reads as empty.
const source = computed(() => sources.value.includes(picked.value) ? picked.value : "");
const limit = ref(pageSize);
const openGroups = reactive(new Set<string>());
// Every change draws the list afresh; a group stays open because openGroups remembers it.
const draw = ref(0);
watch([search, group, source, limit], () => { draw.value++; });

watch([search, group, source], () => {
  const params = new URLSearchParams();
  if (search.value) params.set("q", search.value);
  if (group.value) params.set("group", group.value);
  if (source.value) params.set("source", source.value);
  if (props.query.filter) params.set("filter", props.query.filter);
  if (params.size || currentRoute() !== "#") replaceRoute("catalog/" + enc(props.kind) + (params.size ? "?" + params : ""));
}, { immediate: true });

const filtered = computed(() => {
  const q = search.value.trim().toLowerCase();
  return ids.value.filter(id => {
    const locator = D.value.entitySources?.[id];
    return (!props.catalogIds || props.catalogIds.has(id))
      && (!source.value || sourcesById.value.get(id)!.includes(source.value))
      && (!q || [locator?.original ?? id, D.value.entityOverview?.[id]?.title, attribution(id),
        ...(D.value.entityObservations?.[id] ?? []).map(item => item.original)]
        .some(value => typeof value === "string" && value.toLowerCase().includes(q)));
  });
});
const groups = computed(() => {
  const byKey = new Map<string, string[]>();
  for (const id of filtered.value) {
    const key = source.value || D.value.entitySources?.[id]?.source || "";
    if (!byKey.has(key)) byKey.set(key, []);
    byKey.get(key)!.push(id);
  }
  return Array.from(byKey, ([key, members]) => ({ key, members, visible: members.slice(0, limit.value) }));
});
const shownCount = computed(() => group.value
  ? groups.value.reduce((n, g) => n + g.visible.length, 0)
  : Math.min(limit.value, filtered.value.length));

function onSearch(event: Event) {
  search.value = (event.target as HTMLInputElement).value;
  limit.value = pageSize;
}
function clearFilters() {
  search.value = "";
  picked.value = "";
}
function toggled(key: string, event: Event) {
  if ((event.currentTarget as HTMLDetailsElement).open) openGroups.add(key);
  else openGroups.delete(key);
}
</script>

<template>
  <section id="kind-list" data-focus="">
    <a :href="hrefTo('catalog')" class="crumb">Catalog</a>
    <h2>{{ kindCount(data, kind, ids.length) }}</h2>
    <p class="sub">{{ kindDescription(data, kind) }}</p>
    <div v-if="standard" class="sub"><a :href="hrefTo('scorecard/' + enc(standard))">{{ title(data, standard) }}</a><p>{{ coverage }}</p></div>
    <div class="report-filters">
      <label>Filter entities<input type="search" aria-label="Filter entities by name" :value="search" @input="onSearch" /></label>
      <label>Source<select v-model="picked" :aria-label="repositoriesOnly ? 'Source repository' : 'Catalog source'" @change="limit = pageSize">
        <option value="">{{ repositoriesOnly ? "All repositories" : "All sources" }}</option>
        <option v-for="key in sources" :key="key" :value="key">{{ sourceLabel(data, key) }}</option>
      </select></label>
      <label>View<select v-model="group" aria-label="Group entities" @change="limit = pageSize">
        <option value="">Full list</option>
        <option value="repository">{{ repositoriesOnly ? "By repository" : "By source" }}</option>
      </select></label>
    </div>
    <div>
      <template v-if="!filtered.length">
        <p class="empty">No entities match.</p>
        <button v-if="search || source" type="button" @click="clearFilters">Clear name and source filters</button>
      </template>
      <template v-else>
        <template v-if="group">
          <details v-for="g in groups" :key="draw + ' ' + g.key" :open="openGroups.has(g.key)" class="federated-catalog-group" @toggle="toggled(g.key, $event)">
            <summary>{{ sourceLabel(data, g.key) + " · " + g.members.length }}</summary>
            <CatalogFederatedRow v-for="id in g.visible" :key="id" :data="data" :entity="id" :kind="kind" :kind-cards="kindCards" :standard="standard" :attribution="attribution(id)" />
          </details>
        </template>
        <template v-else>
          <CatalogFederatedRow v-for="id in filtered.slice(0, limit)" :key="draw + ' ' + id" :data="data" :entity="id" :kind="kind" :kind-cards="kindCards" :standard="standard" :attribution="attribution(id)" />
        </template>
        <button v-if="shownCount < filtered.length" :key="draw" type="button" @click="limit += pageSize">{{ "Show more (" + shownCount + " of " + filtered.length + ")" }}</button>
      </template>
    </div>
  </section>
</template>
