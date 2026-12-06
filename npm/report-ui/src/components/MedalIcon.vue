<script setup lang="ts">
/** A medal in its level's colour; none is a dashed outline, a scorecard's only level a check (`medal`). */
import { computed } from "vue";
import { ONLY_LEVEL, fill, known } from "../lib/levels";

const props = withDefaults(defineProps<{ level: string; size?: number }>(), { size: 56 });
const none = computed(() => props.level === "none" || !known(props.level));
const c = computed(() => fill(props.level));
</script>

<template>
  <svg :width="size" :height="size" viewBox="0 0 56 56" aria-hidden="true">
    <path d="M18 4h8l-4 22h-8z" :fill="none ? 'var(--line)' : 'var(--accent)'" opacity=".85" />
    <path d="M30 4h8l2 22h-8z" :fill="none ? 'var(--line)' : 'var(--accent)'" opacity=".6" />
    <circle cx="28" cy="34" r="17" :fill="none ? 'var(--card)' : c" :stroke="none ? 'var(--muted)' : c" :stroke-width="none ? 2.5 : 0" :stroke-dasharray="none ? '4 3' : ''" />
    <circle v-if="!none" cx="28" cy="34" r="12" fill="none" stroke="#fff" stroke-opacity=".55" stroke-width="1.5" />
    <text v-if="level === 'not scored'" x="28" y="41" text-anchor="middle" font-size="20" font-weight="700" fill="var(--muted)" font-family="inherit">?</text>
    <path v-else-if="!none && ONLY_LEVEL.has(level)" d="M21 34.5l5 5 9.5-10" fill="none" stroke="#fff" stroke-opacity=".9" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round" />
    <path v-else-if="!none" d="M28 26.5l2.3 4.7 5.2.8-3.8 3.7.9 5.1-4.6-2.4-4.6 2.4.9-5.1-3.8-3.7 5.2-.8z" fill="#fff" fill-opacity=".8" />
  </svg>
</template>
