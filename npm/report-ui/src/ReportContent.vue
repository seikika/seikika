<script setup lang="ts">
import { ref, watchPostEffect } from "vue";

const props = defineProps<{ build: () => Node | Node[] | null; as?: "div" | "span" | "section" }>();
const element = ref<HTMLElement>();
watchPostEffect(() => {
  if (!element.value) return;
  const content = props.build();
  const nodes = content ? [content].flat() : [];
  const mounted = element.value.childNodes;
  // An unchanged subtree keeps its keyboard focus when the surrounding shell updates.
  if (mounted.length === nodes.length && nodes.every((node, i) => mounted[i] === node)) return;
  element.value.replaceChildren(...nodes);
});
</script>

<template><component :is="as ?? 'div'" ref="element"></component></template>
