<script setup lang="ts">
/** The self-service actions that can target the entity. */
import { hrefTo } from "../../lib/nav";
import type { BlockContext } from "../types";

defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
</script>

<template>
  <p><a :href="hrefTo('actions?entity=' + encodeURIComponent(ctx.id))">Preview actions for {{ ctx.title }}</a></p>
</template>
