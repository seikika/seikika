<script setup lang="ts">
import { ref, watch } from "vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";

interface Service {
  id: string;
  name: string;
  kind: string;
  owner: string;
  tier: string;
  source: string;
  notes: string;
  series?: number[];
  incidents?: number;
  level?: string;
}
const props = defineProps<{
  rows: Service[];
  grouping?: string[];
  columnVisibility?: Record<string, boolean>;
  height?: string;
}>();
const grouping = ref(props.grouping ?? ["kind"]);
const columnOrder = ref<string[]>([]);
const columnVisibility = ref(props.columnVisibility ?? {});
const pinned = ref(["name"]);
watch(() => props.grouping, value => { if (value) grouping.value = value; });

const columns: DataGridColumn<Service>[] = [
  { id: "name", header: "Name", group: "Identity", size: 220, value: row => row.name, href: row => "#entity/" + encodeURIComponent(row.id), context: row => row.id },
  { id: "kind", header: "Kind", group: "Identity", value: row => row.kind },
  { id: "owner", header: "Owner", group: "Ownership", value: row => row.owner || "Unassigned", groupKey: row => row.owner || "" },
  { id: "source", header: "Source", group: "Ownership", value: row => row.source },
  { id: "tier", header: "Tier", group: "Properties", visible: false, value: row => row.tier || "Unassigned", groupKey: row => row.tier || "" },
  { id: "notes", header: "Notes", group: "Properties", visible: false, size: 280, value: row => row.notes },
  { id: "level", header: "Level", group: "Properties", presentation: "level", type: "level", levels: ["none", "bronze", "silver", "gold"], value: row => row.level },
  { id: "incidents", header: "Incidents", group: "Properties", type: "number", size: 120, value: row => row.incidents },
  { id: "entities", header: "Entities", group: "Activity", aggregate: "count", groupable: false, size: 110, value: () => 1 },
  { id: "series", header: "Assessments", group: "Activity", aggregate: "sum-series", groupable: false, seriesLabel: "Assessments · 7 days", size: 150, value: row => row.series },
];
</script>

<template>
  <DataGrid :columns="columns" :rows="rows" :row-key="row => row.id" :caption="rows.length.toLocaleString() + ' services'"
    v-model:grouping="grouping" v-model:column-order="columnOrder" v-model:column-visibility="columnVisibility"
    v-model:pinned="pinned" :height="height" />
</template>
