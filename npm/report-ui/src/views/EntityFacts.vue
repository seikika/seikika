<script setup lang="ts">
/** An entity's featured facts, as its kind's manifest `display` lists them, under the page heading. */
import { computed } from "vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import { factText, fieldValue, kindDisplay } from "../lib/kind-display";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport; id: string; kind: string }>();
const facts = computed(() => {
  const fields = { ...props.data.entities?.[props.id]?.fields, ...props.data.entityOverview?.[props.id] };
  return kindDisplay(props.data, props.kind).facts
    .map(fact => {
      const raw = fieldValue(fields, fact.field);
      // A value the reader may not see keeps its lock and who can see it, not a dash.
      const redacted = raw && typeof raw === "object" && (raw as { redacted?: boolean }).redacted ? raw : undefined;
      return { ...fact, redacted, text: factText(fact, raw) };
    });
});
</script>

<template>
  <dl v-if="facts.length" class="entity-facts" aria-label="Key facts">
    <div v-for="fact in facts" :key="fact.field" :title="!fact.redacted && fact.text === '—' ? 'Not recorded in this snapshot' : fact.description"><dt>{{ fact.label }}</dt><dd><DataValue v-if="fact.redacted" :value="fact.redacted" /><template v-else>{{ fact.text }}</template></dd></div>
  </dl>
</template>
