<script setup lang="ts">
/**
 * An entity page laid out from a page spec: one section per question, each holding blocks.
 * Sections whose blocks have no data are left out. An unknown block shows a notice in its place.
 * A block with display expressions takes the values the core evaluated for this entity
 * (`views[id].blocks["section/index"]`): hidden by `when`, a notice for an error, or its filled-in
 * parameters. Without them (an older report) the block is left out rather than shown unevaluated.
 */
import { computed } from "vue";
import { builtinBlocks } from "./blocks";
import BlockFrame from "./BlockFrame.vue";
import type { BlockDef } from "./blocks";
import type { BlockContext, PageSpec } from "./types";

interface Placed { name: string; def?: BlockDef; params: Record<string, unknown>; error?: string }

const props = defineProps<{ spec: PageSpec; ctx: BlockContext }>();
/** Whether a block's parameters hold an expression the core evaluates (entity-pages.md §7). */
const template = (value: unknown): boolean => typeof value === "string" ? value.includes("${")
  : Array.isArray(value) ? value.some(template)
  : value != null && typeof value === "object" && Object.values(value).some(template);
const dynamic = (name: string, params: Record<string, unknown>) => name === "table" || "when" in params || template(params);
const sections = computed(() => props.spec.sections.flatMap(section => {
  const values = props.ctx.data.views?.[props.ctx.id]?.blocks ?? {};
  const blocks = (section.blocks ?? []).flatMap((ref, i): Placed[] => {
    const [name, raw] = Object.entries(ref)[0] ?? [];
    if (!name) return [];
    let params = raw ?? {};
    if (dynamic(name, params)) {
      const value = values[`${section.id}/${i}`];
      if (!value || "hidden" in value) return [];
      if ("error" in value) return [{ name, params, error: value.error }];
      params = value.params;
    }
    const def = builtinBlocks[name];
    if (!def) return [{ name, params }];
    return def.requires(props.ctx, params) ? [{ name, def, params }] : [];
  });
  return blocks.length ? [{ ...section, blocks }] : [];
}));
</script>

<template>
  <slot name="before" />
  <component :is="section.collapsed ? 'details' : 'section'" v-for="section in sections" :key="section.id" class="entity-question" :class="'layout-' + (section.layout ?? 'stack')" :data-section="section.id">
    <summary v-if="section.collapsed"><h3>{{ section.question ?? section.id }}</h3></summary>
    <h3 v-else-if="section.question">{{ section.question }}</h3>
    <div class="entity-question-blocks">
      <template v-for="(block, i) in section.blocks" :key="i + block.name">
        <p v-if="block.error" class="block-error" role="note">The <code>{{ block.name }}</code> block could not be shown: {{ block.error }}</p>
        <BlockFrame v-else-if="block.def" :name="block.name" :def="block.def" :ctx="ctx" :params="block.params" />
        <p v-else class="block-error" role="note">No block is named <code>{{ block.name }}</code>.</p>
      </template>
    </div>
  </component>
</template>
