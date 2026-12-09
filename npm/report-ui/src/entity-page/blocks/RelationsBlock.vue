<script setup lang="ts">
/** The entities this one relates to, in and out, with the kind's relation labels. */
import { computed } from "vue";
import CatalogEntityFacts from "../../CatalogEntityFacts.vue";
import { blockLabels } from "../../lib/relation-labels";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const labels = computed(() => blockLabels(props.params));
</script>

<template>
  <CatalogEntityFacts :data="ctx.data" :summary="ctx.summary" :id="ctx.id" :relationships="ctx.relationships" part="relations" heading="h4" :labels="labels" />
</template>
