<script setup lang="ts">
/**
 * Review a named selection of records together across types.
 * @pageId catalog.collection
 * @audience maintainer
 * @task inspect-collection
 * @alternative catalog.detail - A type list is limited to a single kind.
 */
import { computed, ref, watch } from "vue";
import CollectionView from "@seikika/ui/components/CollectionView.vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import { filterRows, type DataGridColumn } from "@seikika/ui/data-grid";
import { useGridView } from "@seikika/ui/grid-view";
import { entityNamer } from "../lib/entity-relations";
import { factText, factValue, fieldLabel, fieldValue } from "../lib/kind-display";
import { kindTitle } from "../lib/kinds";
import { useListLayout } from "../lib/list-layout";
import { collectionDefinitions, collectionRows, type CollectionRow } from "../lib/named-collections";
import { hrefTo, liveQuery, replaceRoute } from "../lib/nav";
import type { Route } from "../lib/routes";
import type { CatalogCollection, CatalogReport } from "../types";
import CatalogKindCard from "./CatalogKindCard.vue";

const props = defineProps<{ data: CatalogReport; route: Route; collection: CatalogCollection }>();
const definitions = computed(() => collectionDefinitions(props.data, props.collection));
const rows = computed(() => collectionRows(props.data, props.collection));
const query = ref("");
watch(() => props.route.query?.q, text => { query.value = text ?? ""; }, { immediate: true });
function search(text: string) {
  query.value = text;
  const params = liveQuery();
  params.set("collection", props.collection.name);
  if (text) params.set("q", text); else params.delete("q");
  replaceRoute("catalog?" + params);
}
const searched = computed(() => {
  const term = query.value.trim().toLocaleLowerCase();
  return term ? rows.value.filter(row => [row.name, row.kind, row.id].some(v => v.toLocaleLowerCase().includes(term))) : rows.value;
});
const columns = computed<DataGridColumn<CollectionRow>[]>(() => [
  { id: "name", header: "Name", value: row => row.name, href: row => row.href, size: 180 },
  { id: "kind", header: "Kind", value: row => kindTitle(props.data, row.kind) },
  ...props.collection.columns.map((field): DataGridColumn<CollectionRow> => {
    const label = fieldLabel(field);
    const definition = props.collection.kinds.map(k => definitions.value?.[k]?.fields?.[field]).find(Boolean);
    const type = definition?.type ?? "string";
    const spec = { field, label, type, unit: definition?.unit, featured: true };
    const name = entityNamer(props.data);
    const comparison = (row: CollectionRow) => {
      const value = factValue(spec, fieldValue(row.fields, field));
      return type === "ref" && typeof value === "string" && value ? name(value) || value : value;
    };
    return { id: "f:" + field, header: label, type: type === "boolean" ? "boolean" : ["number", "integer"].includes(type) ? "number" : "text",
      value: row => factText(spec, fieldValue(row.fields, field), name), filterValue: comparison,
      sortValue: row => {
        const value = comparison(row);
        return typeof value === "boolean" ? Number(value) : value;
      } };
  }),
]);
const layout = useListLayout(() => props.route, () => "collection:" + props.collection.name);
const { grouping, columnOrder, columnVisibility, pinned, filters, match, sorting } = useGridView(
  () => "seikika.grid.v1:collection:" + props.collection.name,
  () => ({ grouping: [], columnOrder: [], columnVisibility: {}, pinned: ["name"], filters: [], match: "all", sorting: [] }),
);
const shown = computed(() => filterRows(searched.value, columns.value, filters.value, match.value));
const limit = ref(48);
watch([query, filters], () => { limit.value = 48; }, { deep: true });
</script>

<template>
  <section id="catalog-collection" data-focus="">
    <nav class="crumb" aria-label="Breadcrumb"><a :href="hrefTo('catalog')">Catalog</a></nav>
    <h2 tabindex="-1">{{ collection.title }}</h2>
    <p v-if="collection.description" class="lede">{{ collection.description }}</p>
    <CollectionView v-model:layout="layout" :query="query" noun="entities" :shown="shown.length" :total="rows.length"
      search-label="Search collection" @update:query="search">
      <template #notice>
        <button v-if="filters.length" class="link" @click="filters = []">Clear grid filters</button>
      </template>
      <template #empty>
        <p class="empty">{{ rows.length ? "No entities match the current filters." : "No entities in this snapshot match this collection." }}</p>
        <button v-if="query" class="link" @click="search('')">Clear search</button>
      </template>
      <template #cards>
        <div class="cards kind-cards">
          <CatalogKindCard v-for="row in shown.slice(0, limit)" :key="row.id" :data="data" :row="row" :kind-label="kindTitle(data, row.kind)" :facts="row.facts" />
        </div>
        <button v-if="shown.length > limit" class="link" @click="limit += 48">Show more entities</button>
      </template>
      <template #grid>
        <DataGrid v-model:grouping="grouping" v-model:column-order="columnOrder" v-model:column-visibility="columnVisibility" v-model:pinned="pinned"
          v-model:filters="filters" v-model:match="match" v-model:sorting="sorting" :columns="columns" :rows="searched"
          :row-key="row => row.id" :caption="collection.title" leaf-noun="entities" height="min(75vh, 44rem)" />
      </template>
    </CollectionView>
  </section>
</template>
