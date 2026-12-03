<script setup lang="ts">
/** Every scorecard that rates the entity, with its level and rules. */
import EntityScores from "../../views/EntityScores.vue";
import type { BlockContext } from "../types";

defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
</script>

<template>
  <EntityScores :data="ctx.data" :summary="ctx.summary" :id="ctx.id" />
</template>
