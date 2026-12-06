<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import CascadeSelect from "@seikika/ui/components/CascadeSelect.vue";
import type { CascadeNode } from "@seikika/ui/cascade-select";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";

interface Service {
  id: string;
  name: string;
  kind: string;
  owner: string;
  source: string;
}
const rows: Service[] = [
  { id: "service:checkout", name: "Checkout", kind: "Service", owner: "Payments", source: "Payments" },
  { id: "service:refunds", name: "Refunds", kind: "Service", owner: "Payments", source: "Payments" },
  { id: "service:catalog", name: "Catalog", kind: "Service", owner: "Commerce", source: "Commerce" },
  { id: "team:payments", name: "Payments", kind: "Team", owner: "Commerce", source: "Commerce" },
  { id: "service:ledger", name: "Ledger", kind: "Service", owner: "", source: "Finance" },
];
const fields = [["kind", "Kind"], ["owner", "Owner"], ["source", "Source"]] as const;
const filters = ref<{ field: typeof fields[number][0]; value: string }[]>([]);
const selection = ref<string[][]>([]);
const filtered = computed(() => rows.filter(row => filters.value.every(filter => (row[filter.field] || "Unassigned") === filter.value)));
const nodes = computed<CascadeNode[]>(() => {
  const taken = new Set(filters.value.map(filter => filter.field));
  return fields.filter(([field]) => !taken.has(field)).map(([field, label]) => {
    const values = [...new Set(filtered.value.map(row => row[field] || "Unassigned"))].sort();
    return { label, value: field, disabled: values.length === 0, children: values.map(value => ({ label: value, value })) };
  });
});
function add(paths: string[][]) {
  const path = paths[0];
  if (!path || path.length < 2) return;
  const field = path[0] as typeof fields[number][0];
  const value = path[1];
  if (filters.value.some(filter => filter.field === field)) return;
  filters.value = [...filters.value, { field, value }];
  // Show the path, then clear it. A controlled value that stays [] does not reset the machine.
  selection.value = [path];
  nextTick(() => { selection.value = []; });
}
const columns: DataGridColumn<Service>[] = [
  { id: "name", header: "Name", value: row => row.name },
  { id: "kind", header: "Kind", value: row => row.kind },
  { id: "owner", header: "Owner", value: row => row.owner || "Unassigned" },
  { id: "source", header: "Source", value: row => row.source },
];
</script>

<template>
  <CascadeSelect label="Filter by" placeholder="Choose a property" :nodes="nodes" :model-value="selection" @update:model-value="add" />
  <div v-if="filters.length" class="chips" aria-label="Property filters">
    <button v-for="filter in filters" :key="filter.field" type="button" :aria-label="'Remove filter ' + filter.field"
      @click="filters = filters.filter(other => other.field !== filter.field)">{{ filter.field }} = {{ filter.value }} ×</button>
  </div>
  <DataGrid :columns="columns" :rows="filtered" :row-key="row => row.id" :caption="filtered.length + ' services'" />
</template>

<style scoped>
.chips { display: flex; flex-wrap: wrap; gap: var(--space-2); margin: var(--space-2) 0; }
button {
  min-height: 2.25rem;
  padding: var(--space-1) var(--space-2);
  color: var(--color-accent);
  background: var(--color-accent-bg);
  border: 1px solid transparent;
  border-radius: var(--space-1);
  font: inherit;
  cursor: pointer;
}
</style>
