<script setup lang="ts">
import { computed } from "vue";
import DocumentNodes from "../document-nodes";
import type { Json } from "../api";

/** One JSON Schema of an API operation, already resolved and bounded by the server. */
const props = defineProps<{ schema: Json; label?: string }>();
const LIMITS: [string, string][] = [
  ["format", "format"], ["const", "always"], ["default", "default"], ["example", "example"], ["pattern", "pattern"],
  ["minimum", "min"], ["maximum", "max"], ["minLength", "min length"], ["maxLength", "max length"],
  ["minItems", "min items"], ["maxItems", "max items"],
];
const FLAGS: [string, string][] = [["nullable", "nullable"], ["readOnly", "read-only"], ["writeOnly", "write-only"], ["deprecated", "deprecated"]];
const CHOICES: [string, string][] = [["allOf", "All of"], ["oneOf", "One of"], ["anyOf", "Any of"]];
const facts = computed(() => [
  ...LIMITS.filter(([key]) => props.schema?.[key] !== undefined).map(([key, name]) => name + " " + props.schema[key]),
  ...FLAGS.filter(([key]) => props.schema?.[key]).map(([, name]) => name),
]);
const type = computed(() => {
  const schema = props.schema;
  if (!schema) return "any";
  const own = schema.type || (CHOICES.some(([key]) => schema[key]) ? "" : "any");
  return [schema.name, own].filter(Boolean).join(" · ");
});
</script>

<template>
  <div class="schema">
    <p>
      <strong v-if="label">{{ label }}</strong>{{ " " }}<code>{{ type }}</code>{{ " " }}<span v-if="facts.length" class="sub">{{ facts.join(" · ") }}</span>{{ " " }}<span v-if="schema?.recursive" class="sub">Contains itself, described above.</span>{{ " " }}<span v-if="schema?.external" class="sub">Defined outside this file: {{ schema.external }}</span>{{ " " }}<span v-if="schema?.truncated" class="sub">Not shown in full. Open the source for the rest.</span>
    </p>
    <DocumentNodes :nodes="schema?.description" />
    <p v-if="schema?.enum" class="sub">One of <template v-for="(value, at) in schema.enum" :key="at"><code>{{ value }}</code>{{ " " }}</template></p>
    <ul v-if="schema?.properties">
      <li v-for="property in schema.properties" :key="property.name">
        <SchemaView :schema="property.schema" :label="property.name + (property.required ? ' (required)' : '')" />
      </li>
    </ul>
    <ul v-if="schema?.items"><li><SchemaView :schema="schema.items" label="Each item" /></li></ul>
    <ul v-if="schema?.values"><li><SchemaView :schema="schema.values" label="Each value" /></li></ul>
    <template v-for="[key, name] in CHOICES" :key="key">
      <template v-if="schema?.[key]">
        <p class="sub">{{ name }}</p>
        <ul><li v-for="(part, at) in schema[key]" :key="at"><SchemaView :schema="part" /></li></ul>
      </template>
    </template>
  </div>
</template>
