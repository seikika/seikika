<script setup lang="ts">
/** A fold that is still open when the reader comes back with the browser's Back. `name` is its name on the page. */
import { onUnmounted } from "vue";
import { keptInPlace } from "@seikika/ui/place";

const props = defineProps<{ name: string; summary: string }>();
const open = keptInPlace("open " + props.name, false);
/** A link to a section of the same page makes a new history entry, and Back can return to that one. */
function carry() {
  const kept = { [("open " + props.name)]: open.value, ...history.state?.kept };
  open.value = kept["open " + props.name];
  history.replaceState({ ...history.state, kept }, "");
}
addEventListener("hashchange", carry);
onUnmounted(() => removeEventListener("hashchange", carry));
</script>

<template>
  <details :open="open" @toggle="open = ($event.currentTarget as HTMLDetailsElement).open"><summary>{{ summary }}</summary><slot /></details>
</template>
