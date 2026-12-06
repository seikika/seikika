<script setup lang="ts">
import type { Api } from "@zag-js/cascade-select";
import { defaultRangeExtractor, useVirtualizer } from "@tanstack/vue-virtual";
import { computed, ref, watch } from "vue";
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

const scroller = ref<HTMLElement | null>(null);
const highlightedIndex = computed(() => {
  const index = nodeState.value.highlightedIndex;
  return typeof index === "number" && index >= 0 && index < children.value.length ? index : -1;
});
const virtualizer = useVirtualizer(computed(() => ({
  count: children.value.length,
  getScrollElement: () => scroller.value,
  estimateSize: () => 44,
  overscan: 12,
  initialRect: { width: 176, height: 288 },
  getItemKey: (index: number) => props.collection.getNodeValue(children.value[index]!) ?? index,
  rangeExtractor: (range) => {
    const pin = highlightedIndex.value;
    if (pin < 0 || (pin >= range.startIndex && pin <= range.endIndex)) return defaultRangeExtractor(range);
    const span = Math.max(range.endIndex - range.startIndex, 1);
    const start = Math.max(0, Math.min(pin - Math.floor(span / 2), Math.max(0, range.count - span - 1)));
    const end = Math.min(range.count - 1, start + span);
    return defaultRangeExtractor({ ...range, startIndex: start, endIndex: end });
  },
})));
watch(highlightedIndex, index => {
  if (index >= 0) virtualizer.value.scrollToIndex(index, { align: "auto" });
});
const virtualRows = computed(() => virtualizer.value.getVirtualItems().flatMap(row => {
  const item = children.value[row.index];
  return item ? [{ row, item }] : [];
}));
const padStart = computed(() => virtualRows.value[0]?.row.start ?? 0);
const padEnd = computed(() => {
  const last = virtualRows.value.at(-1)?.row;
  if (!last) return 0;
  return Math.max(0, virtualizer.value.getTotalSize() - last.end);
});
</script>

<template>
  <ul ref="scroller" v-bind="listAttrs()">
    <li v-if="padStart" class="sk-cascade-pad" aria-hidden="true" :style="{ height: padStart + 'px' }"></li>
    <li v-for="{ row, item } in virtualRows" :key="collection.getNodeValue(item)" v-bind="optionAttrs(item, row.index)" :data-index="row.index" :ref="node => node && virtualizer.measureElement(node as Element)">
      <span v-bind="api.getItemTextProps(itemProps(item, row.index))">{{ item.label }}</span>
      <span v-if="itemState(item, row.index).hasChildren" class="sk-cascade-branch" aria-hidden="true">›</span>
      <span v-bind="api.getItemIndicatorProps(itemProps(item, row.index))" aria-hidden="true">✓</span>
    </li>
    <li v-if="padEnd" class="sk-cascade-pad" aria-hidden="true" :style="{ height: padEnd + 'px' }"></li>
  </ul>
  <CascadeSelectLevel v-if="nodeState.highlightedChild && collection.isBranchNode(nodeState.highlightedChild)"
    :node="nodeState.highlightedChild as CascadeNode" :api="api" :collection="collection"
    :index-path="[...indexPath, nodeState.highlightedIndex]"
    :value="[...value, collection.getNodeValue(nodeState.highlightedChild)]" />
</template>
