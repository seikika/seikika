<script setup lang="ts">
/** Where the entity's source lives: a link, or its path when the portal has no repository to link it to. The block is left out when nothing says where. */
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
  <p v-else-if="path" class="entity-location"><code>{{ path }}</code> <small class="sub">no link: the portal's <code>repository</code> policy (<code>url</code>, <code>branch</code>) would add one</small></p>
</template>
