<script setup lang="ts">
import { computed, ref } from "vue";
import { safeWebHref, words } from "./entity";
/** Displays a catalog value, including redaction markers and entity references. */
interface Props {
  /** Value to display. Nullish values and empty text show a dash, and objects should be JSON-serializable. */
  value: unknown;
  /** Builds a URL for entity references. Omit it to display those references as text. */
  entityHref?: (id: string) => string;
  /** Names an entity reference, such as `Rust` for `language:rust`. Omit it to show the id. */
  entityName?: (id: string) => string | undefined;
  /** Items of a long list shown before a "show all" button. Nested values show in full. */
  limit?: number;
  /** Show a list of records with the same few keys as a table. Leave it off inside a table cell. */
  tables?: boolean;
  /** Opt into catalog field formatting for the outer value. */
  field?: { type?: string; unit?: string };
}
const props = withDefaults(defineProps<Props>(), { entityName: undefined, limit: 12, tables: false, field: undefined });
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
/** Records that hold a name and an address are links to follow, not a table of addresses to copy. */
const links = computed(() => {
  if (!props.field || columns.value.length !== 2 || !["title", "url"].every(key => columns.value.includes(key))) return [];
  const found = (props.value as Row[]).map(row => ({ title: String(row.title || row.url), href: safeWebHref(row.url) }));
  return found.every((link): link is { title: string; href: string } => Boolean(link.href)) ? found : [];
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
const referenceName = computed(() => reference.value ? props.entityName?.(props.value as string) || (props.value as string) : "");
const web = computed(() => props.field && safeWebHref(props.value));
const tags = computed(() => props.field && items.value.length > 0 && items.value.every(item => typeof item === "string" && item.length <= 40));
const date = computed(() => props.field && typeof props.value === "string" && /^\d{4}-\d{2}-\d{2}$/.test(props.value)
  && Number.isFinite(Date.parse(props.value)) ? props.value : undefined);
</script>

<template>
  <span v-if="redaction" class="redacted" :title="redaction.requires && 'Needs ' + redaction.requires">
    🔒 {{ redaction.visible_to ? 'Visible to ' + redaction.visible_to : redaction.reason ?? 'Permission required' }}
  </span>
  <span v-else-if="value == null || value === ''" class="muted">—</span>
  <a v-else-if="reference" :href="reference" :title="referenceName !== value ? String(value) : undefined">{{ referenceName }}</a>
  <a v-else-if="web" :href="web">{{ value }}</a>
  <span v-else-if="links.length" class="sk-field-links"><a v-for="link in links" :key="link.title + link.href" :href="link.href">{{ link.title }}</a></span>
  <template v-else-if="columns.length">
    <table class="sk-records" :class="{ 'sk-field-records': field }" :tabindex="field ? 0 : undefined">
      <thead><tr><th v-for="key in columns" :key="key" scope="col">{{ words(key) }}</th></tr></thead>
      <tbody><tr v-for="(row, index) in items" :key="index"><td v-for="key in columns" :key="key"><DataValue :value="(row as Row)[key]" :entity-href="entityHref" :entity-name="entityName" /></td></tr></tbody>
    </table>
    <button v-if="items.length < (value as unknown[]).length" type="button" class="sk-show-all" @click="expanded = true">and {{ ((value as unknown[]).length - items.length).toLocaleString() }} more</button>
  </template>
  <template v-else-if="Array.isArray(value)">
    <span v-if="!value.length" class="muted">none</span>
    <span v-else-if="tags" class="sk-field-tags">
      <span v-for="(item, index) in items" :key="index" class="sk-field-tag"><DataValue :value="item" :entity-href="entityHref" :entity-name="entityName" /></span>
    </span>
    <template v-else><template v-for="(item, index) in items" :key="index"><template v-if="index">, </template><DataValue :value="item" :entity-href="entityHref" :entity-name="entityName" :limit="Infinity" /></template></template>
    <template v-if="items.length < value.length">{{ " " }}<button type="button" class="sk-show-all" @click="expanded = true">and {{ (value.length - items.length).toLocaleString() }} more</button></template>
  </template>
  <span v-else-if="pairs.length" class="sk-pairs"><template v-for="([key, item], index) in pairs" :key="key"><template v-if="index"> · </template><span class="muted">{{ words(key) }}</span>{{ " " }}<DataValue :value="item" :entity-href="entityHref" :entity-name="entityName" :limit="limit" /></template></span>
  <span v-else-if="typeof value === 'object'" class="muted">none</span>
  <span v-else-if="field && typeof value === 'number'" class="sk-field-number">{{ value.toLocaleString("en", { maximumSignificantDigits: 21 }) }}<small v-if="field.unit">{{ field.unit === "%" ? "%" : "\u00a0" + field.unit }}</small></span>
  <span v-else-if="field && typeof value === 'boolean'" class="sk-field-tag">{{ value ? "Yes" : "No" }}</span>
  <span v-else-if="typeof value === 'boolean'">{{ value ? "yes" : "no" }}</span>
  <time v-else-if="date" :datetime="date">{{ date }}</time>
  <span v-else-if="field?.type === 'enum'" class="sk-field-tag">{{ value }}</span>
  <span v-else>{{ String(value) }}</span>
</template>

<style scoped>
.sk-field-tags { display:inline-flex; flex-wrap:wrap; gap:4px; }
.sk-field-links { display:inline-flex; flex-wrap:wrap; gap:4px 14px; }
.sk-field-tag { display:inline-block; padding:0 5px; border-radius:var(--radius-sm); background:var(--color-tint); }
.sk-field-number { font-weight:var(--font-weight-bold); font-variant-numeric:tabular-nums; }
.sk-field-number small { font-weight:var(--font-weight-regular); }
.sk-field-records { overflow-wrap:normal; }
.sk-field-records th { white-space:nowrap; }
</style>
