<script setup lang="ts">
/** What the kind is, in its own package's words. */
import { computed } from "vue";
import { kindTitle } from "../../lib/kinds";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const about = computed(() => props.ctx.data.kinds?.[props.ctx.kind]?.description?.trim());
</script>

<template>
  <p class="entity-about"><b>{{ kindTitle(ctx.data, ctx.kind) }}.</b> {{ about }}</p>
</template>
