<script setup lang="ts">
/** An entity's featured facts, as its kind's manifest `display` lists them, under the page heading. */
import { computed } from "vue";
import { factText, fieldValue, kindDisplay } from "../lib/kind-display";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport; id: string; kind: string }>();
const facts = computed(() => {
  const fields = { ...props.data.entities?.[props.id]?.fields, ...props.data.entityOverview?.[props.id] };
  return kindDisplay(props.data, props.kind).facts
    .map(fact => ({ ...fact, text: factText(fact, fieldValue(fields, fact.field)) }));
});
</script>

<template>
  <dl v-if="facts.length" class="entity-facts" aria-label="Key facts">
    <div v-for="fact in facts" :key="fact.field" :title="fact.text === '—' ? 'Not recorded in this snapshot' : fact.description"><dt>{{ fact.label }}</dt><dd>{{ fact.text }}</dd></div>
  </dl>
</template>
