<script setup lang="ts">
import { ref, watch } from "vue";
import type { Query } from "../lib/routes";
import { guideRoute, guideHref } from "../lib/guide";
import { go } from "../lib/nav";
import DirectorySearch from "./DirectorySearch.vue";

const props = defineProps<{ query: Query; view: string; label: string }>();
const term = ref("");
watch(() => props.query, q => { term.value = q.q ?? ""; }, {immediate:true});
function submit() {
  const {focus,group,outcome,filter} = props.query;
  go(guideRoute(props.view,props.query,{focus,group,outcome,filter,q:term.value.trim() || undefined}));
}
</script>

<template>
  <form role="search" :aria-label="label" @submit.prevent="submit">
    <DirectorySearch v-model="term" :label="label" />
    <button type="submit" class="sk-button">Search</button>
    <a v-if="query.q || query.focus || query.group || query.outcome" :href="guideHref(view,query)">Reset filters</a>
  </form>
</template>

<style scoped>
form { display:flex; flex-wrap:wrap; gap:8px; align-items:center; margin-block:12px; }
form button,form a { min-height:44px; display:flex; align-items:center; }
</style>
