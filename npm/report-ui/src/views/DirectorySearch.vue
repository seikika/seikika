<script setup lang="ts">
import { ref } from "vue";
const search = defineModel<string>({ required: true });
defineProps<{ label: string; placeholder?: string }>();
const input = ref<HTMLInputElement>();
function clear() {
  search.value = "";
  input.value?.focus();
}
</script>

<template>
  <div class="fd-search">
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="10" cy="10" r="7" /><path d="m15 15 6 6" /></svg>
    <input ref="input" v-model="search" type="text" :aria-label="label" :placeholder="placeholder || label">
    <button v-if="search" type="button" aria-label="Clear search" @click="clear">Clear</button>
  </div>
</template>
