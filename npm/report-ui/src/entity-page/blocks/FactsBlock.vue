<script setup lang="ts">
/** The facts the kind's display features. */
import EntityFacts from "../../views/EntityFacts.vue";
import type { BlockContext } from "../types";

defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
</script>

<template>
  <EntityFacts :data="ctx.data" :id="ctx.id" :kind="ctx.kind" />
</template>
