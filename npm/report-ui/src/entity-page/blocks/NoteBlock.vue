<script setup lang="ts">
/** A sentence the kind's page writes about the entity, with `${…}` values filled in by the core (`note`). */
import { computed } from "vue";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const text = computed(() => typeof props.params.text === "string" ? props.params.text : "");
</script>

<template>
  <p class="entity-note">{{ text }}</p>
</template>
