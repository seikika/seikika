<script setup lang="ts">
/**
 * An aliased source's own fields under its own kind (`facet`), so what it reports that the
 * steward's kind doesn't define is kept, not dropped (views[id].foreign).
 */
import { computed } from "vue";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const facets = computed(() => props.ctx.data.views?.[props.ctx.id]?.foreign ?? []);
const value = (v: unknown) => typeof v === "boolean" ? (v ? "yes" : "no") : v == null ? "—" : typeof v === "object" ? JSON.stringify(v) : String(v);
</script>

<template>
  <div class="facets">
    <section v-for="f in facets" :key="f.portal + f.kind" class="facet" :data-portal="f.portal">
      <h4>As {{ f.portal }}'s {{ f.kind }}</h4>
      <dl class="facet-fields">
        <template v-for="(v, name) in f.fields" :key="name">
          <dt><code>{{ name }}</code></dt>
          <dd>{{ value(v) }}</dd>
        </template>
      </dl>
    </section>
  </div>
</template>
