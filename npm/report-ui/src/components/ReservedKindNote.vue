<script setup lang="ts">
/**
 * What the core says about a kind it declares in every portal (reserved-kinds.md): where its entities
 * come from, the shape of its ids, and its entry in the public reference. Nothing for other kinds, or
 * for a report from before the words were published.
 */
import { computed } from "vue";
import type { ReportData } from "../types";
import RichText from "./RichText.vue";

const props = defineProps<{ data: Pick<ReportData, "kinds">; kind: string; open?: boolean }>();
const docs = computed(() => props.data.kinds?.[props.kind]?.docs);
const href = computed(() => "https://seikika.com/reference/reserved-kinds/#" + props.kind.toLowerCase());
</script>

<template>
  <details v-if="docs" class="reserved-kind" :open="open">
    <summary>Built into every portal</summary>
    <dl>
      <dt>Comes from</dt><dd><RichText :text="docs.source" /></dd>
      <dt>IDs look like</dt><dd><code>{{ docs.id }}</code></dd>
    </dl>
    <p><a :href="href">Fields, relations and what you can add to it</a></p>
  </details>
</template>

<style scoped>
.reserved-kind { margin-block: .6rem; }
.reserved-kind summary { min-height: 28px; }
.reserved-kind dl { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: .3rem 1rem; margin-block: .5rem; }
.reserved-kind dt { color: var(--muted); }
.reserved-kind dd { margin: 0; overflow-wrap: anywhere; }
@media (max-width: 480px) {
  .reserved-kind dl { grid-template-columns: minmax(0, 1fr); gap: .1rem; }
  .reserved-kind dd { margin-block-end: .5rem; }
}
</style>
