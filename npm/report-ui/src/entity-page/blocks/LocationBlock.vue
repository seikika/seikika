<script setup lang="ts">
/** Where the entity's source lives, or why the page can't say. */
import { computed } from "vue";
import { safeWebHref } from "@seikika/ui/entity";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const words: Record<string, string> = {
  sourceUrl: "its sourceUrl field",
  repositoryUrl: "its repositoryUrl field",
  policy: "its path, in the portal's repository",
};
const at = computed(() => {
  const loc = props.ctx.data.views?.[props.ctx.id]?.location;
  const href = safeWebHref(loc?.url);
  return loc && href ? { href, from: words[loc.from] ?? loc.from } : undefined;
});
const path = computed(() => {
  const value = props.ctx.data.entities?.[props.ctx.id]?.fields?.path ?? props.ctx.data.entityOverview?.[props.ctx.id]?.path;
  return typeof value === "string" ? value : undefined;
});
</script>

<template>
  <p v-if="at" class="entity-location"><a :href="at.href">{{ path ?? at.href }}</a> <small class="sub">from {{ at.from }}</small></p>
  <p v-else class="sub entity-location">No source reports where this lives.
    <template v-if="path">It has the path <code>{{ path }}</code>; the portal's <code>repository</code> policy (<code>url</code>, <code>branch</code>) would link it.</template>
    <template v-else>A <code>sourceUrl</code> field, or a <code>path</code> with the portal's <code>repository</code> policy, would link it.</template>
  </p>
</template>
