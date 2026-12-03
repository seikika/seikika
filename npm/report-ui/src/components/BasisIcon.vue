<script setup lang="ts">
/** A spark for an agent-judged rule, a gauge for a tool-checked one (`basisIcon`). */
defineProps<{ basis: string }>();
</script>

<template>
  <svg v-if="basis === 'judged'" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M6 .6l1.5 3.8 3.9 1.6-3.9 1.6L6 11.4 4.5 7.6.6 6l3.9-1.6z" fill="currentColor" /></svg>
  <svg v-else width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
    <path d="M1.4 9.2a4.6 4.6 0 0 1 9.2 0" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
    <path d="M6 9.2l2.3-3.3" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
    <circle cx="6" cy="9.2" r="1.2" fill="currentColor" />
  </svg>
</template>
