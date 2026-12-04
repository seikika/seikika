<script setup lang="ts">
/**
 * One block, behind its own error boundary: a block that throws shows a notice in its place. Each
 * block is one element, so a section's layout places blocks, not the parts a block draws.
 */
import { onErrorCaptured, ref } from "vue";
import type { BlockContext } from "./types";
import type { BlockDef } from "./blocks";

defineProps<{ name: string; def: BlockDef; ctx: BlockContext; params: Record<string, unknown> }>();
const failed = ref<string>();
onErrorCaptured(err => {
  failed.value = err instanceof Error ? err.message : String(err);
  return false;
});
</script>

<template>
  <div class="entity-block" :data-block="name">
    <p v-if="failed" class="block-error" role="note"><b>The {{ name }} block could not be shown.</b> {{ failed }}</p>
    <component :is="def.component" v-else :ctx="ctx" :params="params" />
  </div>
</template>
