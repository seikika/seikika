<script setup lang="ts">
/** Pass, fail, not run and not assessed, each a segment, so the counts are the whole bar (`checkBar`). */
import { computed } from "vue";

const props = defineProps<{ parts: readonly { cls: string; n: number }[]; label: string }>();
const total = computed(() => props.parts.reduce((s, p) => s + p.n, 0) || 1);
</script>

<template>
  <div class="kpi-bar parts" role="img" :aria-label="label"><span v-for="(p, i) in parts.filter(p => p.n > 0)" :key="i" :class="p.cls" :style="{ width: (100 * p.n) / total + '%' }"></span></div>
</template>
