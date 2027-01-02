<script setup lang="ts">
import { inject, type TemplateRef } from "vue";
import { MenuContent, MenuItem, MenuItemGroup, MenuItemGroupLabel, MenuPositioner, MenuRoot, MenuSeparator, MenuTrigger } from "@ark-ui/vue/menu";

const overlays = inject<TemplateRef<HTMLElement> | null>("seikika-sheet-overlays", null);

/**
 * One column's menu in the data grid: sort, filter, group, move, pin and hide, the commands a column
 * header offers in most data grids. Built on the Ark UI menu, so it opens from the keyboard and
 * arrow keys move through it.
 */
interface Props {
  /** Column header text, used in the trigger's accessible name. */
  header: string;
  /** Current sort of this column. */
  sort: "asc" | "desc" | false;
  /** Whether the column can be sorted. */
  canSort: boolean;
  /** Whether the column can be grouped. */
  canGroup: boolean;
  /** Whether rows are grouped by this column. */
  grouped: boolean;
  /** Whether the column can be filtered. */
  canFilter: boolean;
  /** Whether the column has a filter condition. */
  filtered: boolean;
  /** Whether the column is pinned to the start edge. */
  pinned: boolean;
  /** Whether the column is first among visible columns, which disables Move left. */
  first: boolean;
  /** Whether the column is last among visible columns, which disables Move right. */
  last: boolean;
  /** Whether hiding is allowed: the last visible column stays. */
  canHide: boolean;
}
defineProps<Props>();

/** The command a reader picked. */
export type ColumnCommand = "sort-asc" | "sort-desc" | "sort-clear" | "filter" | "group" | "ungroup" | "left" | "right" | "pin" | "unpin" | "hide";
const emit = defineEmits<{ command: [command: ColumnCommand] }>();
</script>

<template>
  <MenuRoot :positioning="{ placement: 'bottom-end' }" @select="emit('command', $event.value as ColumnCommand)">
    <MenuTrigger class="sk-colmenu-trigger" :aria-label="'Column options for ' + header" :data-active="sort || grouped || filtered ? '' : undefined">
      <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><circle cx="8" cy="3.5" r="1.4" /><circle cx="8" cy="8" r="1.4" /><circle cx="8" cy="12.5" r="1.4" /></svg>
    </MenuTrigger>
    <Teleport :to="overlays ?? 'body'">
      <MenuPositioner>
        <MenuContent class="sk-colmenu">
          <MenuItemGroup v-if="canSort">
            <MenuItemGroupLabel class="sk-colmenu-label">Sort</MenuItemGroupLabel>
            <MenuItem value="sort-asc" :data-checked="sort === 'asc' ? '' : undefined">Sort ascending<span v-if="sort === 'asc'" class="sk-sr"> (current)</span></MenuItem>
            <MenuItem value="sort-desc" :data-checked="sort === 'desc' ? '' : undefined">Sort descending<span v-if="sort === 'desc'" class="sk-sr"> (current)</span></MenuItem>
            <MenuItem v-if="sort" value="sort-clear">Clear sort</MenuItem>
          </MenuItemGroup>
          <MenuSeparator v-if="canSort && (canFilter || canGroup)" />
          <MenuItem v-if="canFilter" value="filter">{{ filtered ? "Edit filter…" : "Filter…" }}</MenuItem>
          <MenuItem v-if="canGroup && !grouped" value="group">Group by {{ header }}</MenuItem>
          <MenuItem v-if="grouped" value="ungroup">Stop grouping by {{ header }}</MenuItem>
          <MenuSeparator v-if="canFilter || canGroup" />
          <MenuItem value="left" :disabled="first">Move left</MenuItem>
          <MenuItem value="right" :disabled="last">Move right</MenuItem>
          <MenuItem :value="pinned ? 'unpin' : 'pin'">{{ pinned ? "Unpin" : "Pin to start" }}</MenuItem>
          <MenuSeparator />
          <MenuItem value="hide" :disabled="!canHide">Hide column</MenuItem>
        </MenuContent>
      </MenuPositioner>
    </Teleport>
  </MenuRoot>
</template>
