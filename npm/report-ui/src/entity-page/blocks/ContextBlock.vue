<script setup lang="ts">
/** The campaigns, tracks and writing review the entity takes part in. */
import CatalogEntityContext from "../../CatalogEntityContext.vue";
import type { BlockContext } from "../types";

defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
</script>

<template>
  <CatalogEntityContext :data="ctx.data" :id="ctx.id" heading="h4" />
</template>
