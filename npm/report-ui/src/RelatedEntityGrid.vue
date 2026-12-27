<script setup lang="ts">
import { computed } from "vue";
import { keptInPlace } from "@seikika/ui/place";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import type { CatalogReport } from "./types";
import type { Summary } from "./lib/summary";
import { sourceLabel } from "./lib/federation";
import { fieldLabel, fieldValue } from "./lib/kind-display";
import { relationshipPeerName } from "./lib/entity-relations";
import { kindTitle } from "./lib/kind-title";
import { catalogEntityPath } from "./lib/routes";
import { hrefTo } from "./lib/nav";

const props = defineProps<{ data: CatalogReport; summary: Summary; peers: string[]; label: string }>();
// A page can hold several of these grids; each one has its own label.
const query = keptInPlace("related:" + props.label, "");
const rows = computed(() => props.peers.map(id => {
  const kind = props.summary.kindOf[id];
  const source = props.data.entitySources?.[id];
  const original = source?.original ?? id;
  const fields = props.data.entities?.[id]?.fields;
  return { id, original, name: relationshipPeerName(props.data, id), kind,
    source: source?.source ? sourceLabel(props.data, source.source) : "", fields,
    href: kind ? hrefTo(catalogEntityPath(props.data, id)) : undefined };
}));
type Row = typeof rows.value[number];
const shown = computed(() => {
  const q = query.value.trim().toLowerCase();
  return q ? rows.value.filter(row => [row.name, row.original].some(value => value.toLowerCase().includes(q))) : rows.value;
});
const columns = computed<DataGridColumn<Row>[]>(() => {
  const kinds = new Set(rows.value.map(row => row.kind));
  const kind = kinds.size === 1 ? rows.value[0]?.kind : undefined;
  const field = kind === "Field" ? "fieldType" : kind && props.data.kinds?.[kind]?.display?.groupBy;
  const extra = field && rows.value.some(row => typeof fieldValue(row.fields, field) === "string") ? field : undefined;
  return [
    { id: "name", header: kind ? kindTitle(props.data, kind) : "Entity", size: 260, groupable: false,
      value: row => row.name, href: row => row.href, context: row => row.name !== row.original ? row.original : undefined },
    ...(kinds.size > 1 ? [{ id: "kind", header: "Kind", size: 130, groupable: false,
      value: (row: Row) => kindTitle(props.data, row.kind) }] : []),
    ...(extra ? [{ id: `field:${extra}`, header: fieldLabel(extra), size: 130, groupable: false, value: (row: Row) => {
      const value = fieldValue(row.fields, extra);
      return typeof value === "string" ? value : undefined;
    } }] : []),
    ...(new Set(rows.value.map(row => row.source)).size > 1 ? [{ id: "source", header: "Source", size: 150,
      groupable: false, value: (row: Row) => row.source }] : []),
  ];
});
</script>

<template>
  <div class="related-grid">
    <label class="related-search"><span>Search related entities</span>
      <input v-model="query" type="search" />
    </label>
    <DataGrid :caption="label" :columns="columns" :rows="shown" :row-key="row => row.id"
      :initial-sort="[{ id: 'name' }]" :page-size="25" height="none" />
  </div>
</template>

<style scoped>
.related-grid { min-inline-size:0; }
.related-search { display:grid; gap:4px; max-inline-size:22rem; margin-block:4px 10px; }
.related-search input { min-inline-size:0; }
.related-grid :deep(caption) { position:absolute; inline-size:1px; block-size:1px; padding:0; overflow:hidden; clip-path:inset(50%); white-space:nowrap; }
</style>
