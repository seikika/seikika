<script setup lang="ts">
import { computed } from "vue";
import ValueProvenance from "@seikika/ui/components/ValueProvenance.vue";
import { ruleTrace } from "../lib/judgment-provenance";
import { ruleTitle } from "../lib/rules";
import type { ReportData, Score } from "../types";

const props = defineProps<{ data: ReportData; card: string; rule: string; score: Score; subject?: string; awaitingReview?: boolean }>();
const label = computed(() => [ruleTitle(props.card, props.rule), props.subject].filter(Boolean).join(" · "));
const trace = computed(() => ruleTrace(props.data, props.card, props.rule, props.score, props.awaitingReview));
</script>

<template>
  <ValueProvenance v-if="trace" :label="label" :trace="trace" />
</template>
