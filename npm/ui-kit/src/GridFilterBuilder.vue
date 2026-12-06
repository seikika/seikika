<script setup lang="ts" generic="T">
import { computed, nextTick, ref } from "vue";
import { filterChoices, filterNeedsValue, filterOps, type DataGridColumn, type DataGridFilter, type DataGridFilterOp, type DataGridMatch } from "./data-grid";

/**
 * The grid's filter: a list of conditions, each a column, a comparison and a value, joined by "all"
 * or "any". Values are picked from a list when a column has few of them, and typed otherwise.
 */
interface Props {
  /** Columns that can be filtered. */
  columns: DataGridColumn<T>[];
  /** Every row before filtering, for the pick lists. */
  rows: readonly T[];
}
const props = defineProps<Props>();
const filters = defineModel<DataGridFilter[]>("filters", { required: true });
const match = defineModel<DataGridMatch>("match", { default: "all" });

const byId = computed(() => new Map(props.columns.map(column => [column.id, column])));
const choices = computed(() => new Map(props.columns.map(column => [column.id, filterChoices(props.rows, column)])));
const list = ref<HTMLElement | null>(null);

function typeOf(id: string) {
  return byId.value.get(id)?.type ?? "text";
}
function update(index: number, patch: Partial<DataGridFilter>) {
  const next = filters.value.slice();
  const merged = { ...next[index], ...patch };
  if (patch.column && patch.column !== next[index].column) {
    merged.op = filterOps(typeOf(patch.column))[0].op;
    delete merged.value;
  }
  if (!filterNeedsValue(merged.op)) delete merged.value;
  next[index] = merged;
  filters.value = next;
}
function remove(index: number) {
  filters.value = filters.value.filter((_, at) => at !== index);
}
/** Adds a condition, on `column` when given, and focuses its value. */
async function add(column?: string) {
  const id = column && byId.value.has(column) ? column : props.columns[0]?.id;
  if (!id) return;
  filters.value = [...filters.value, { column: id, op: filterOps(typeOf(id))[0].op }];
  await nextTick();
  const rows = list.value?.querySelectorAll<HTMLElement>(".sk-filter-row");
  rows?.[rows.length - 1]?.querySelector<HTMLElement>("[data-value], select[data-op]")?.focus();
}
/** Focuses the value, or else the comparison, of the condition at `index`. */
function focus(index: number) {
  list.value?.querySelectorAll<HTMLElement>(".sk-filter-row")[index]?.querySelector<HTMLElement>("[data-value], select[data-op]")?.focus();
}
defineExpose({ add, focus });
</script>

<template>
  <div class="sk-filter" role="group" aria-label="Filter rows">
    <p v-if="filters.length > 1" class="sk-filter-match">
      <label>Show rows that match
        <select v-model="match"><option value="all">all</option><option value="any">any</option></select>
        of these conditions</label>
    </p>
    <ul ref="list" class="sk-filter-list">
      <li v-for="(filter, index) in filters" :key="index" class="sk-filter-row">
        <span class="sk-filter-join" aria-hidden="true">{{ index === 0 ? "Where" : match === "all" ? "and" : "or" }}</span>
        <select :value="filter.column" :aria-label="'Condition ' + (index + 1) + ' column'" @change="update(index, { column: ($event.target as HTMLSelectElement).value })">
          <option v-for="column in columns" :key="column.id" :value="column.id">{{ column.header }}</option>
        </select>
        <select data-op :value="filter.op" :aria-label="'Condition ' + (index + 1) + ' comparison'" @change="update(index, { op: ($event.target as HTMLSelectElement).value as DataGridFilterOp })">
          <option v-for="item in filterOps(typeOf(filter.column))" :key="item.op" :value="item.op">{{ item.label }}</option>
        </select>
        <template v-if="filterNeedsValue(filter.op)">
          <select v-if="choices.get(filter.column) && filter.op !== 'contains' && filter.op !== 'not-contains'" data-value :value="filter.value ?? ''" :aria-label="'Condition ' + (index + 1) + ' value'" @change="update(index, { value: ($event.target as HTMLSelectElement).value })">
            <option value="">(any value)</option>
            <option v-for="choice in choices.get(filter.column)" :key="choice" :value="choice">{{ choice }}</option>
          </select>
          <input v-else data-value :type="typeOf(filter.column) === 'number' ? 'number' : 'text'" :value="filter.value ?? ''" :aria-label="'Condition ' + (index + 1) + ' value'" placeholder="Value" @input="update(index, { value: ($event.target as HTMLInputElement).value })" />
        </template>
        <button type="button" class="sk-filter-remove" :aria-label="'Remove condition ' + (index + 1)" @click="remove(index)">×</button>
      </li>
    </ul>
    <p class="sk-filter-actions">
      <button type="button" @click="add()">Add condition</button>
      <button v-if="filters.length" type="button" @click="filters = []">Clear all</button>
    </p>
  </div>
</template>
