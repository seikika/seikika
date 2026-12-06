<script setup lang="ts">
/** A small count as pips, at most twelve (`kpiPips`). */
defineProps<{ on: number; total: number; label: string }>();
</script>

<template>
  <div class="kpi-pips" role="img" :aria-label="label"><span v-for="i in Math.min(total, 12)" :key="i" :class="i - 1 < on ? 'on' : ''"></span></div>
</template>
