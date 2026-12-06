<script setup lang="ts">
/** Ahead, at parity, behind or not measured, with its mark (`standingChip`). */
import { STANDING_MARK } from "../lib/tracks";

defineProps<{ standing?: string | null; text?: string | null }>();
</script>

<template>
  <span :class="'standing ' + (standing || 'unknown')">{{ STANDING_MARK[standing || "unknown"] + " " + (text || ((standing || "unknown") === "unknown" ? "not measured" : standing)) }}</span>
</template>
