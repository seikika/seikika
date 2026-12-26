<script setup lang="ts">
/** One select for each field that readers narrow a kind by, such as its owner. */
defineProps<{ picks: { id: string; label: string; values: string[] }[]; picked: (id: string) => string }>();
defineEmits<{ pick: [id: string, event: Event] }>();
</script>

<template>
  <label v-for="item in picks" :key="item.id" class="kind-source kind-pick"><span class="sr">{{ item.label }}</span><select :value="picked(item.id)" @change="$emit('pick', item.id, $event)">
    <option value="">{{ item.label + ": any" }}</option>
    <option v-for="option in item.values" :key="option" :value="option">{{ option }}</option>
  </select></label>
</template>
