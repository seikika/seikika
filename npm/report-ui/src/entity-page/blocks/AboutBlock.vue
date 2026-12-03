<script setup lang="ts">
/** What the kind is: the kind's `display.about`, else its description. */
import { computed } from "vue";
import { kindTitle } from "../../lib/kinds";
import { aboutOf } from "../about";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const about = computed(() => aboutOf(props.ctx, props.params));
</script>

<template>
  <p class="entity-about"><b>{{ kindTitle(ctx.data, ctx.kind) }}.</b> {{ about.text }}
    <a v-if="about.link" :href="about.link" rel="noopener">Read more</a></p>
</template>
