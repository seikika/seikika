<script setup lang="ts">
import type { Api } from "@zag-js/cascade-select";
import { computed } from "vue";
import type { CascadeNode } from "./cascade-select";
import CascadeSelectLevel from "./CascadeSelectLevel.vue";

/**
 * One column of a cascade select, plus the next column when a branch is highlighted.
 * `CascadeSelect` renders this. Callers use that component.
 */
interface Props {
  /** Parent node whose children this column lists. The root uses the synthetic root. */
  node: CascadeNode;
  /** Index path of `node` from the root. The root path is empty. */
  indexPath: number[];
  /** Value path of `node`. The root path is empty. */
  value: string[];
  /** Connected Zag cascade-select API. */
  api: Api;
  /** Tree collection that owns `node`. */
  collection: Api["collection"];
}
const props = defineProps<Props>();

const nodeProps = computed(() => ({
  indexPath: props.indexPath,
  value: props.value,
  item: props.node,
}));
const nodeState = computed(() => props.api.getItemState(nodeProps.value));
const children = computed(() => props.collection.getNodeChildren(props.node) as CascadeNode[]);

function itemProps(item: CascadeNode, index: number) {
  return {
    indexPath: [...props.indexPath, index],
    value: [...props.value, props.collection.getNodeValue(item)],
    item,
  };
}
function itemState(item: CascadeNode, index: number) {
  return props.api.getItemState(itemProps(item, index));
}
function listAttrs() {
  const attrs = { ...props.api.getListProps(nodeProps.value) };
  // role=group does not use aria-level. The machine reports the root as level 0.
  delete attrs["aria-level"];
  return attrs;
}
function optionAttrs(item: CascadeNode, index: number) {
  const attrs = { ...props.api.getItemProps(itemProps(item, index)) };
  // A listbox option does not expand. The next column follows the highlight.
  delete attrs["aria-expanded"];
  delete attrs["aria-haspopup"];
  delete attrs["aria-controls"];
  delete attrs["aria-owns"];
  attrs.role = "option";
  return attrs;
}
</script>

<template>
  <ul v-bind="listAttrs()">
    <li v-for="(item, index) in children" :key="collection.getNodeValue(item)" v-bind="optionAttrs(item, index)">
      <span v-bind="api.getItemTextProps(itemProps(item, index))">{{ item.label }}</span>
      <span v-if="itemState(item, index).hasChildren" class="sk-cascade-branch" aria-hidden="true">›</span>
      <span v-bind="api.getItemIndicatorProps(itemProps(item, index))" aria-hidden="true">✓</span>
    </li>
  </ul>
  <CascadeSelectLevel v-if="nodeState.highlightedChild && collection.isBranchNode(nodeState.highlightedChild)"
    :node="nodeState.highlightedChild as CascadeNode" :api="api" :collection="collection"
    :index-path="[...indexPath, nodeState.highlightedIndex]"
    :value="[...value, collection.getNodeValue(nodeState.highlightedChild)]" />
</template>
