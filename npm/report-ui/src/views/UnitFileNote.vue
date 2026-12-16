<script setup lang="ts">
import { computed } from "vue";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData }>();
const nested = computed(() => props.data.catalog.Unit?.some(id => props.data.entities?.[id]?.fields?.parent));
</script>

<template>
  <p v-if="nested && data.kinds?.Unit?.fields?.files && data.kinds.Unit.fields.languages">
    Unit totals include tracked files across languages. Nested units can count the same files.
    If a module and its checkout share a root, count that tree once. Language totals cover only files in that language.
  </p>
</template>
