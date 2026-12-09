<script setup lang="ts">
/** Every field, from each source that reports the entity; a Service with runtime code shows that. */
import CatalogEntityFacts from "../../CatalogEntityFacts.vue";
import ServiceRuntime from "../../ServiceRuntime.vue";
import type { BlockContext } from "../types";

defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
</script>

<template>
  <ServiceRuntime v-if="ctx.service" :data="ctx.data" :id="ctx.id" :detail="ctx.service" />
  <CatalogEntityFacts v-else :data="ctx.data" :summary="ctx.summary" :id="ctx.id" :relationships="ctx.relationships" part="fields" heading="h4" />
</template>
