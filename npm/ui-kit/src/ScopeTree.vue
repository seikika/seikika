<script setup lang="ts">
import { computed, ref, useId, watch } from "vue";
import { createTreeCollection, TreeViewLabel, TreeViewRoot, TreeViewTree } from "@ark-ui/vue/tree-view";
import ScopeTreeNode from "./ScopeTreeNode.vue";
import { ancestorsOf, countScopes, filterScopes, type ScopeNode } from "./scope-tree";

/**
 * Choose one scope in a hierarchy, such as an organization's divisions, portals and repositories.
 * Arrow keys move, Right and Left open and close a branch, Enter selects, typing jumps to a name.
 * Above `filterAt` nodes a filter field narrows the tree and keeps each match's ancestors.
 * Built on the Ark UI tree view (Zag.js).
 */
interface Props {
  /** The hierarchy. */
  nodes: ScopeNode[];
  /** Accessible and visible label of the tree. */
  label: string;
  /** Show the label visibly. */
  showLabel?: boolean;
  /** Show the filter field when the tree has at least this many nodes. */
  filterAt?: number;
}
const props = withDefaults(defineProps<Props>(), { showLabel: true, filterAt: 10 });
const selected = defineModel<string>({ default: "" });

const query = ref("");
const visible = computed(() => filterScopes(props.nodes, query.value));
const collection = computed(() => createTreeCollection<ScopeNode>({
  rootNode: { value: "__root__", label: "", children: visible.value },
  nodeToValue: node => node.value,
  nodeToString: node => node.label,
}));
/**
 * A small hierarchy starts fully open. A large one opens its first two levels and the path to the
 * selection, so it starts readable and the filter finds the rest.
 */
const OPEN_ALL_UP_TO = 24;
function shallowBranches(nodes: ScopeNode[], depth = 0, limit = countScopes(props.nodes) <= OPEN_ALL_UP_TO ? Infinity : 1): string[] {
  return depth > limit ? [] : nodes.flatMap(node => node.children?.length ? [node.value, ...shallowBranches(node.children, depth + 1, limit)] : []);
}
const opened = ref<string[]>([...shallowBranches(props.nodes), ...ancestorsOf(props.nodes, selected.value) ?? []]);
// Branches that arrive later (a federation still loading its children) open by the same rule; ones the reader closed stay closed.
let known = new Set(shallowBranches(props.nodes));
watch(() => props.nodes, nodes => {
  const next = shallowBranches(nodes);
  const added = next.filter(value => !known.has(value));
  known = new Set([...known, ...next]);
  if (added.length) opened.value = [...new Set([...opened.value, ...added, ...ancestorsOf(nodes, selected.value) ?? []])];
});
// A selection made from outside (a link to a deep scope) opens the path to it.
watch(selected, value => {
  const path = ancestorsOf(props.nodes, value) ?? [];
  if (path.some(v => !opened.value.includes(v))) opened.value = [...new Set([...opened.value, ...path])];
});
const expanded = computed({
  get: () => query.value ? collection.value.getBranchValues() : [...new Set(opened.value)],
  set: value => { if (!query.value) opened.value = value; },
});
const selection = computed({
  get: () => selected.value ? [selected.value] : [],
  set: value => { if (value[0] !== undefined) selected.value = value[0]; },
});
const filterable = computed(() => countScopes(props.nodes) >= props.filterAt);
const filterId = "sk-scope-filter-" + useId();
</script>

<template>
  <div class="sk-tree-wrap">
    <template v-if="filterable">
      <label class="sk-sr" :for="filterId">Filter {{ label }}</label>
      <input :id="filterId" v-model="query" class="sk-input sk-tree-filter" type="search" :placeholder="'Filter ' + label.toLowerCase() + '…'" autocomplete="off" />
    </template>
    <TreeViewRoot v-model:selected-value="selection" v-model:expanded-value="expanded" :collection="collection" selection-mode="single" class="sk-tree">
      <TreeViewLabel as-child><div :class="showLabel ? 'sk-tree-heading' : 'sk-sr'">{{ label }}</div></TreeViewLabel>
      <TreeViewTree class="sk-tree-list">
        <ScopeTreeNode v-for="(node, index) in collection.rootNode.children" :key="node.value" :node="node" :index-path="[index]" />
      </TreeViewTree>
      <p v-if="!visible.length" class="sk-tree-none" role="status">No scope matches “{{ query }}”.</p>
    </TreeViewRoot>
  </div>
</template>
