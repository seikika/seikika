<script setup lang="ts">
/** A fold that is still open when the reader comes back with the browser's Back. `name` is its name on the page. */
import { keptInPlace } from "@seikika/ui/place";

const props = defineProps<{ name: string; summary: string }>();
const open = keptInPlace("open " + props.name, false);
</script>

<template>
  <details :open="open" @toggle="open = ($event.currentTarget as HTMLDetailsElement).open"><summary>{{ summary }}</summary><slot /></details>
</template>
