<script setup lang="ts">
/**
 * An entity page laid out from a page spec: one section per question, each holding blocks.
 * Sections whose blocks have no data are left out. An unknown block shows a notice in its place.
 */
import { computed } from "vue";
import { builtinBlocks } from "./blocks";
import BlockFrame from "./BlockFrame.vue";
import type { BlockDef } from "./blocks";
import type { BlockContext, PageSpec } from "./types";

interface Placed { name: string; def?: BlockDef; params: Record<string, unknown> }

const props = defineProps<{ spec: PageSpec; ctx: BlockContext }>();
const sections = computed(() => props.spec.sections.flatMap(section => {
  const blocks = (section.blocks ?? []).flatMap((ref): Placed[] => {
    const [name, params] = Object.entries(ref)[0] ?? [];
    if (!name) return [];
    const def = builtinBlocks[name];
    if (!def) return [{ name, params: params ?? {} }];
    return def.requires(props.ctx, params ?? {}) ? [{ name, def, params: params ?? {} }] : [];
  });
  return blocks.length ? [{ ...section, blocks }] : [];
}));
</script>

<template>
  <slot name="before" />
  <section v-for="section in sections" :key="section.id" class="entity-question" :class="'layout-' + (section.layout ?? 'stack')" :data-section="section.id">
    <h3 v-if="section.question">{{ section.question }}</h3>
    <div class="entity-question-blocks">
      <template v-for="(block, i) in section.blocks" :key="i + block.name">
        <BlockFrame v-if="block.def" :name="block.name" :def="block.def" :ctx="ctx" :params="block.params" />
        <p v-else class="block-error" role="note">No block is named <code>{{ block.name }}</code>.</p>
      </template>
    </div>
  </section>
</template>
