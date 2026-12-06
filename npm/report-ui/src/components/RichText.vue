<script setup lang="ts">
/**
 * Manifest prose: code in backticks, the first glossary term focusable with its definition, decision
 * citations dropped. With `data`, another scorecard's id links to it under its title (`rich`, `richCards`).
 */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import type { ReportData } from "../types";
import { enc } from "../lib/href";
import { richSegments } from "../lib/text";

const props = defineProps<{ text: unknown; data?: ReportData; self?: string }>();
const segments = computed(() => richSegments(props.text, props.data, props.self));
</script>

<template>
  <template v-for="(seg, i) in segments" :key="i">
    <code v-if="seg.kind === 'code'">{{ seg.text }}</code>
    <abbr v-else-if="seg.kind === 'gloss'" class="gloss" tabindex="0" :data-tip="seg.def">{{ seg.text }}<span class="sr">{{ " (" + seg.def + ")" }}</span></abbr>
    <a v-else-if="seg.kind === 'card'" :href="hrefTo('scorecard/' + enc(seg.name))">{{ seg.text }}</a>
    <template v-else>{{ seg.text }}</template>
  </template>
</template>
