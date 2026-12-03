<script setup lang="ts">
/** The entities this one relates to, in and out. */
import CatalogEntityFacts from "../../CatalogEntityFacts.vue";
import type { BlockContext } from "../types";

defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
</script>

<template>
  <CatalogEntityFacts :data="ctx.data" :summary="ctx.summary" :id="ctx.id" part="relations" heading="h4" />
</template>
