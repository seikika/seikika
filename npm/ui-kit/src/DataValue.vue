<script setup lang="ts">
import { computed, ref } from "vue";
import { words } from "./entity";
/** Displays a catalog value, including redaction markers and entity references. */
interface Props {
  /** Value to display. Nullish values and empty text show a dash, and objects should be JSON-serializable. */
  value: unknown;
  /** Builds a URL for entity references. Omit it to display those references as text. */
  entityHref?: (id: string) => string;
  /** Items of a long list shown before a "show all" button. Nested values show in full. */
  limit?: number;
  /** Show a list of records with the same few keys as a table. Leave it off inside a table cell. */
  tables?: boolean;
}
const props = withDefaults(defineProps<Props>(), { limit: 12, tables: false });
type Row = Record<string, unknown>;
const scalar = (v: unknown) => v == null || ["string", "number", "boolean"].includes(typeof v);
const record = (v: unknown): v is Row => typeof v === "object" && v !== null && !Array.isArray(v) && !(v as { redacted?: unknown }).redacted;
const pairs = computed(() => record(props.value) ? Object.entries(props.value) : []);
const columns = computed(() => {
  const rows = Array.isArray(props.value) ? props.value : [];
  if (!props.tables || !rows.length || !rows.every(row => record(row) && Object.values(row).every(scalar))) return [];
  const keys = [...new Set(rows.flatMap(row => Object.keys(row as Row)))];
  return keys.length <= 6 ? keys : [];
});
const expanded = ref(false);
const items = computed(() => Array.isArray(props.value)
  ? (expanded.value || props.value.length <= props.limit + 2 ? props.value : props.value.slice(0, props.limit))
  : []);
const redaction = computed(() => {
  const value = props.value as { redacted?: boolean; reason?: string; requires?: string; visible_to?: string } | null;
  return value?.redacted ? value : null;
});
const reference = computed(() => typeof props.value === "string" && /^[a-z][a-z0-9-]*:(?!\/\/)[^\s]+$/i.test(props.value)
  ? props.entityHref?.(props.value)
  : undefined);
</script>

<template>
  <span v-if="redaction" class="redacted" :title="redaction.requires && 'Needs ' + redaction.requires">
    🔒 {{ redaction.visible_to ? 'Visible to ' + redaction.visible_to : redaction.reason ?? 'Permission required' }}
  </span>
  <span v-else-if="value == null || value === ''" class="muted">—</span>
  <a v-else-if="reference" :href="reference">{{ value }}</a>
  <template v-else-if="columns.length">
    <table class="sk-records"><thead><tr><th v-for="key in columns" :key="key" scope="col">{{ words(key) }}</th></tr></thead>
      <tbody><tr v-for="(row, index) in items" :key="index"><td v-for="key in columns" :key="key"><DataValue :value="(row as Row)[key]" :entity-href="entityHref" /></td></tr></tbody>
    </table>
    <button v-if="items.length < (value as unknown[]).length" type="button" class="sk-show-all" @click="expanded = true">and {{ ((value as unknown[]).length - items.length).toLocaleString() }} more</button>
  </template>
  <template v-else-if="Array.isArray(value)">
    <span v-if="!value.length" class="muted">none</span>
    <template v-for="(item, index) in items" :key="index"><template v-if="index">, </template><DataValue :value="item" :entity-href="entityHref" :limit="Infinity" /></template>
    <template v-if="items.length < value.length">{{ " " }}<button type="button" class="sk-show-all" @click="expanded = true">and {{ (value.length - items.length).toLocaleString() }} more</button></template>
  </template>
  <span v-else-if="pairs.length" class="sk-pairs"><template v-for="([key, item], index) in pairs" :key="key"><template v-if="index"> · </template><span class="muted">{{ words(key) }}</span>{{ " " }}<DataValue :value="item" :entity-href="entityHref" :limit="limit" /></template></span>
  <span v-else-if="typeof value === 'object'" class="muted">none</span>
  <span v-else-if="typeof value === 'boolean'">{{ value ? "yes" : "no" }}</span>
  <span v-else>{{ String(value) }}</span>
</template>
