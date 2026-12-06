<script setup lang="ts">
/**
 * Each visible portal that reports the entity (`sources`): its title and team, the kind it uses,
 * its packages, and the fields where sources disagree (views[id].sources and reported).
 */
import { computed } from "vue";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const view = computed(() => props.ctx.data.views?.[props.ctx.id]);
const sources = computed(() => view.value?.sources ?? []);
const conflicts = computed(() => Object.entries(view.value?.reported ?? {}).filter(([, r]) => r.conflict));
const show = (v: unknown) => typeof v === "string" ? v : JSON.stringify(v);
</script>

<template>
  <ul class="entity-sources">
    <li v-for="s in sources" :key="s.portal" :data-portal="s.portal">
      <b>{{ s.title ?? s.portal }}</b><template v-if="s.primary"> (primary)</template>
      <span class="sub"><template v-if="s.team"> · team {{ s.team }}</template> · reports it as a {{ s.kind }}<template v-if="s.packages?.length"> · {{ s.packages.map(p => p.version ? `${p.name} ${p.version}` : p.name).join(", ") }}</template></span>
    </li>
  </ul>
  <div v-if="conflicts.length" class="entity-conflicts">
    <p><b>Sources disagree on {{ conflicts.length === 1 ? "one field" : conflicts.length + " fields" }}.</b> The page shows the primary source's value.</p>
    <ul>
      <li v-for="[field, r] in conflicts" :key="field"><code>{{ field }}</code>: <template v-for="(v, portal, i) in r.values" :key="portal"><template v-if="i">; </template>{{ portal }} says {{ show(v) }}</template></li>
    </ul>
  </div>
</template>
