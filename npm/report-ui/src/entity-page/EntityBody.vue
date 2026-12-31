<script setup lang="ts">
/**
 * An entity page laid out from a page spec: one section per question, each holding blocks.
 * Sections whose blocks have no data are left out. An unknown block shows a notice in its place.
 * A block with display expressions takes the values the core evaluated for this entity
 * (`views[id].blocks["section/index"]`): hidden by `when`, a notice for an error, or its filled-in
 * parameters. Without them (an older report) the block is left out rather than shown unevaluated.
 * A block whose name has a `/` is a version 2 extension block, mounted from the catalog registry;
 * one this build doesn't register is left out. With `slotted`, each section names its slot, for a
 * version 2 page extension to place. An extension block can also leave itself out once it has asked
 * its backend.
 */
import { computed, ref, watch } from "vue";
import { builtinBlocks } from "./blocks";
import BlockFrame from "./BlockFrame.vue";
import type { BlockDef } from "./blocks";
import type { BlockContext, PageSpec } from "./types";
import type { BlockExtension } from "../extensions/contract";
import { useCatalogRegistry, useCatalogSettled } from "../extensions/context";
import ExtensionOutlet from "../extensions/ExtensionOutlet.vue";
import { extensionEntity } from "./extension-entity";
import { relationshipObservations } from "../lib/entity-relations";
import { blockLabels } from "../lib/relation-labels";

/** `place` is where the page spec lists it. */
interface Placed { place: number; name: string; def?: BlockDef; extension?: BlockExtension; params: Record<string, unknown>; error?: string }

const props = defineProps<{ spec: PageSpec; ctx: BlockContext; slotted?: boolean }>();
const registry = useCatalogRegistry();
const settled = useCatalogSettled();
/** Extension blocks that asked to be left out of this entity's page, as `section/place`. */
const left = ref(new Set<string>());
watch(() => props.ctx.id, () => { left.value = new Set(); });
/** Whether a block's parameters hold an expression the core evaluates (entity-pages.md §7). */
function template(value: unknown): boolean {
  if (typeof value === "string") return value.includes("${");
  if (Array.isArray(value)) return value.some(template);
  return value != null && typeof value === "object" && Object.values(value).some(template);
}
/** The entity's fields as an extension reads them: every observation merged, the first wins. */
const entity = computed(() => extensionEntity(props.ctx.data, props.ctx.id));
/** A version 2 block this build registers for the kind, when the entity has the fields it needs. */
function extensionBlock(name: string): BlockExtension | undefined {
  const extension = registry?.value.block(name, props.ctx.kind);
  const fields = entity.value.fields;
  const has = (path: string) => {
    const name = path.slice("fields.".length);
    return Object.hasOwn(fields, name) && fields[name] != null;
  };
  return extension && (extension.requires ?? []).every(has) ? extension : undefined;
}
/** Say in the console that the portal lacks a component that the page places, once for each. */
const missing = new Set<string>();
function reportMissing(name: string) {
  if (!registry || !settled?.value || registry.value.has(name) || missing.has(name)) return;
  missing.add(name);
  console.warn(`This portal has no component named ${name}, which its page of ${props.ctx.kind} places.`);
}
const dynamic = (name: string, params: Record<string, unknown>) => name === "table" || "when" in params || template(params);
const resolved = computed(() => props.spec.sections.map(section => {
  const values = props.ctx.data.views?.[props.ctx.id]?.blocks ?? {};
  const blocks = (section.blocks ?? []).flatMap((ref, i): Placed[] => {
    const [name, raw] = Object.entries(ref)[0] ?? [];
    if (!name) return [];
    let params = raw ?? {};
    if (dynamic(name, params)) {
      const value = values[`${section.id}/${i}`];
      if (!value || "hidden" in value) return [];
      if ("error" in value) return [{ place: i, name, params, error: value.error }];
      params = value.params;
    }
    const def = builtinBlocks[name];
    if (def) return [{ place: i, name, def, params }];
    if (!name.includes("/")) return [{ place: i, name, params }];
    const extension = extensionBlock(name);
    if (!extension) reportMissing(name);
    return extension ? [{ place: i, name, extension, params }] : [];
  });
  return { ...section, blocks };
}));
const context = computed(() => {
  if (props.ctx.service || props.slotted) return props.ctx;
  const placements = resolved.value.flatMap(section => section.blocks.filter(block => block.def).map(block => ({ section, block })));
  const fields = placements.filter(({ block }) => block.name === "fields");
  const relations = placements.filter(({ block }) => block.name === "relations");
  if (fields.length !== 1 || relations.length !== 1) return props.ctx;
  // Preserve the visibility an operator chose when either section starts folded.
  if (fields[0].section !== relations[0].section && (fields[0].section.collapsed || relations[0].section.collapsed)) return props.ctx;
  const { data, id, kind } = props.ctx;
  return { ...props.ctx, relationships: relationshipObservations(data, id, kind, blockLabels(relations[0].block.params)) };
});
const sections = computed(() => resolved.value.flatMap(section => {
  const blocks = section.blocks.filter(block => block.extension ? !left.value.has(`${section.id}/${block.place}`)
    : !block.def || block.def.requires(context.value, block.params));
  return blocks.length ? [{ ...section, blocks }] : [];
}));
</script>

<template>
  <slot name="before" />
  <component :is="section.collapsed ? 'details' : 'section'" v-for="section in sections" :key="section.id" class="entity-question" :class="'layout-' + (section.layout ?? 'stack')" :data-section="section.id" :slot="slotted ? section.id : undefined">
    <summary v-if="section.collapsed"><h3>{{ section.question ?? section.id }}</h3></summary>
    <h3 v-else-if="section.question">{{ section.question }}</h3>
    <div class="entity-question-blocks">
      <template v-for="block in section.blocks" :key="block.place + block.name">
        <p v-if="block.error" class="block-error" role="note">The <code>{{ block.name }}</code> block could not be shown: {{ block.error }}</p>
        <BlockFrame v-else-if="block.def" :name="block.name" :def="block.def" :ctx="context" :params="block.params" />
        <ExtensionOutlet v-else-if="block.extension" :extension="block.extension" :entity-id="ctx.id" :kind="ctx.kind" :entity="entity" :params="block.params" @hide="left.add(`${section.id}/${block.place}`)" />
        <p v-else class="block-error" role="note">No block is named <code>{{ block.name }}</code>.</p>
      </template>
    </div>
  </component>
</template>
