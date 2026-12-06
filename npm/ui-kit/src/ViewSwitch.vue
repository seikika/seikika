<script setup lang="ts">
import { COLLECTION_LAYOUTS, type CollectionLayout } from "./collection-view";

/**
 * Switches one collection between cards and the data grid: the kit's segmented control, with an icon
 * beside each word. Toggle buttons with `aria-pressed`, as the style guide's segmented pattern.
 */
interface Props {
  /** Accessible name of the group, such as "Show tracks as". */
  label: string;
}
defineProps<Props>();
const layout = defineModel<CollectionLayout>({ required: true });
</script>

<template>
  <div class="sk-segmented sk-view-switch" role="group" :aria-label="label">
    <button v-for="option in COLLECTION_LAYOUTS" :key="option.value" type="button" :aria-pressed="layout === option.value" @click="layout = option.value">
      <svg v-if="option.value === 'cards'" width="13" height="13" viewBox="0 0 14 14" aria-hidden="true" focusable="false"><path d="M1.5 1.5h4.5v4.5H1.5zm6.5 0h4.5v4.5H8zM1.5 8h4.5v4.5H1.5zm6.5 0h4.5v4.5H8z" fill="none" stroke="currentColor" stroke-width="1.3" /></svg>
      <svg v-else width="13" height="13" viewBox="0 0 14 14" aria-hidden="true" focusable="false"><path d="M1.5 2h11M1.5 5.3h11M1.5 8.6h11M1.5 12h11" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" /></svg>
      {{ option.label }}
    </button>
  </div>
</template>
