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

<style scoped>
.fd-search {
  display:flex; align-items:center; gap:.5rem; padding-inline:.9rem .3rem;
  flex:1 1 19rem; min-width:0; max-width:30rem; background:var(--card);
  border:1px solid var(--color-line-strong); border-radius:.7rem;
}
.fd-search:focus-within { outline:2px solid var(--color-focus); outline-offset:2px; }
svg { color:var(--muted); flex-shrink:0; }
.fd-search :is(input, button) { min-width:0; font:inherit; color:inherit; border:0; }
.fd-search input { flex:1; padding:.8rem 0; background:transparent; }
input:focus-visible { outline:none; }
input::placeholder { color:var(--muted); opacity:1; }
.fd-search button { background:var(--color-tint); padding:.45rem .6rem; min-height:40px; border-radius:.5rem; cursor:pointer; }
@media print { .fd-search { display:none; } }
</style>
