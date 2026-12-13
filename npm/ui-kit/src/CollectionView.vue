<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import ViewSwitch from "./ViewSwitch.vue";
import type { CollectionLayout } from "./collection-view";

/**
 * One list of items, drawn as cards or as the data grid, with a search box and room for filters.
 * Every list of a kind uses it, so readers find the same controls in the same place.
 */
interface Props {
  /** Plural noun for the status line and the switch, such as "tracks". */
  noun: string;
  /** Items shown after filtering. */
  shown: number;
  /** Keep the grid's filter controls available when they exclude every row. */
  keepEmptyGrid?: boolean;
  /** Items before filtering. */
  total: number;
  /** Placeholder and accessible name of the search box. Omit it for a list with no search. */
  searchLabel?: string;
}
const props = defineProps<Props>();
const layout = defineModel<CollectionLayout>("layout", { required: true });
const query = defineModel<string>("query", { default: "" });
const search = ref<HTMLInputElement>();
async function focusSearch() {
  await nextTick();
  search.value?.focus();
}
function clearSearch() {
  query.value = "";
  return focusSearch();
}
const status = computed(() => props.shown === props.total
  ? props.total + " " + props.noun
  : props.shown + " of " + props.total + " " + props.noun);
</script>

<template>
  <div class="sk-collection" :data-layout="layout">
    <div class="sk-collection-bar">
      <label v-if="searchLabel" class="sk-collection-search">
        <span class="sk-sr">{{ searchLabel }}</span>
        <input ref="search" v-model="query" type="search" :placeholder="searchLabel" autocomplete="off" />
      </label>
      <slot name="filters" />
      <p class="sk-collection-status" role="status">{{ status }}</p>
      <ViewSwitch v-model="layout" :label="'Show ' + noun + ' as'" />
    </div>
    <!-- What narrows the list in either view, such as an active filter the reader can remove. -->
    <slot name="notice" />
    <slot v-if="shown === 0 && !(layout === 'grid' && keepEmptyGrid)" name="empty" :clear-search="clearSearch" :focus-search="focusSearch"><p class="sk-collection-empty">No {{ noun }} match.</p></slot>
    <slot v-else-if="layout === 'cards'" name="cards" />
    <slot v-else name="grid" />
  </div>
</template>
