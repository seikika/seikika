<script setup lang="ts">
/** The facts the kind's display features. */
import FactRows from "../../views/FactRows.vue";
import type { BlockContext } from "../types";

defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
</script>

<template>
  <FactRows :data="ctx.data" :id="ctx.id" :kind="ctx.kind" />
</template>
