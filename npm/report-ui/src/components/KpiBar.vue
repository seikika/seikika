<script setup lang="ts">
/** A share as a bar; `hollowPct` is the part of it that passes only because no agent has assessed it (`kpiBar`). */
defineProps<{ pct: number; label: string; short?: boolean; hollowPct?: number }>();
const clamp = (v: number | undefined) => Math.max(0, Math.min(100, v || 0));
</script>

<template>
  <div :class="'kpi-bar' + (short ? ' short' : '')" role="img" :aria-label="label"><span :style="{ width: clamp(pct - (hollowPct || 0)) + '%' }"></span><span v-if="hollowPct" class="hollow" :style="{ width: clamp(hollowPct) + '%' }"></span></div>
</template>
