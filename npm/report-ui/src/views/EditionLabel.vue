<script setup lang="ts">
import { useIdentity } from "../lib/snapshot-identity";
const digest = useIdentity();
</script>

<template>
  <details v-if="digest" class="edition">
    <summary>Data ID · {{ digest.slice(0,12) }}</summary>
    <p>Compare the full ID to distinguish reports with the same snapshot number. This SHA-256 covers the report data in JSON order. It cannot prove who produced the report or which code revision was scanned.</p>
    <code>{{ digest }}</code>
  </details>
</template>

<style scoped>
.edition { margin:4px 0; font-size:14px; color:var(--muted); }
summary { cursor:pointer; min-height:28px; padding-block:4px; font-weight:600; }
code { white-space:normal; overflow-wrap:anywhere; user-select:all; }
</style>
