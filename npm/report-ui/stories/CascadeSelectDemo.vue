<script setup lang="ts">
import { computed, ref } from "vue";
import CascadeSelect from "@seikika/ui/components/CascadeSelect.vue";
import type { CascadeNode } from "@seikika/ui/cascade-select";

const props = defineProps<{
  label: string;
  nodes: CascadeNode[];
  placeholder?: string;
  disabled?: boolean;
  invalid?: boolean;
  error?: string;
  defaultOpen?: boolean;
}>();
const value = ref<string[][]>([]);

function pathLabel(path: string[]) {
  const labels: string[] = [];
  let level = props.nodes;
  for (const itemValue of path) {
    const node = level.find(item => item.value === itemValue);
    if (!node) break;
    labels.push(node.label);
    level = node.children ?? [];
  }
  return labels.join(" / ");
}

const summary = computed(() => value.value.length ? value.value.map(pathLabel).join(", ") : "nothing");
</script>

<template>
  <CascadeSelect :label="label" :nodes="nodes" :placeholder="placeholder" :disabled="disabled" :invalid="invalid"
    :error="error" :default-open="defaultOpen" v-model="value" />
  <p class="sk-label" role="status">Selected {{ summary }}</p>
</template>
