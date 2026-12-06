<script setup lang="ts">
/** A trailing glyph never wraps onto a line of its own: it stays with the last word (`keepWithLast`). */
import { computed } from "vue";

const props = defineProps<{ text: string }>();
const parts = computed(() => {
  const words = props.text.split(" ");
  const last = words.pop();
  return { head: words.length ? words.join(" ") + " " : "", last: last + " " };
});
</script>

<template>{{ parts.head }}<span class="nowrap">{{ parts.last }}<slot /></span></template>
