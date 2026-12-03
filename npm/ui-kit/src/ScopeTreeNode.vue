<script setup lang="ts">
import { TreeViewBranch, TreeViewBranchContent, TreeViewBranchControl, TreeViewBranchIndentGuide, TreeViewBranchIndicator,
  TreeViewBranchText, TreeViewItem, TreeViewItemText, TreeViewNodeProvider } from "@ark-ui/vue/tree-view";
import type { ScopeNode } from "./scope-tree";

/** One node of the scope tree and its children. `ScopeTree` renders it; use `ScopeTree` instead. */
interface Props {
  /** The node to render. */
  node: ScopeNode;
  /** Position of the node from the root, as the Ark tree view expects. */
  indexPath: number[];
}
defineProps<Props>();
defineOptions({ name: "ScopeTreeNode" });
</script>

<template>
  <TreeViewNodeProvider :node="node" :index-path="indexPath">
    <TreeViewBranch v-if="node.children?.length">
      <TreeViewBranchControl class="sk-tree-row">
        <TreeViewBranchIndicator class="sk-tree-chevron" aria-hidden="true">
          <svg width="12" height="12" viewBox="0 0 12 12" focusable="false"><path d="M4.5 2.5L8 6l-3.5 3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
        </TreeViewBranchIndicator>
        <TreeViewBranchText class="sk-tree-text">
          <span class="sk-tree-label">{{ node.label }}</span>
          <span v-if="node.note" class="sk-tree-note">{{ node.note }}</span>
        </TreeViewBranchText>
        <span v-if="node.count != null" class="sk-tree-count">{{ node.count.toLocaleString() }}</span>
      </TreeViewBranchControl>
      <TreeViewBranchContent class="sk-tree-children">
        <TreeViewBranchIndentGuide class="sk-tree-guide" />
        <ScopeTreeNode v-for="(child, index) in node.children" :key="child.value" :node="child" :index-path="[...indexPath, index]" />
      </TreeViewBranchContent>
    </TreeViewBranch>
    <TreeViewItem v-else class="sk-tree-row">
      <span class="sk-tree-chevron" aria-hidden="true" />
      <TreeViewItemText class="sk-tree-text">
        <span class="sk-tree-label">{{ node.label }}</span>
        <span v-if="node.note" class="sk-tree-note">{{ node.note }}</span>
      </TreeViewItemText>
      <span v-if="node.count != null" class="sk-tree-count">{{ node.count.toLocaleString() }}</span>
    </TreeViewItem>
  </TreeViewNodeProvider>
</template>
