<script setup lang="ts">
/** One scorecard's level in a catalog row, or that the entity is outside the scorecard's scope. */
import LevelPill from "../components/LevelPill.vue";
import type { CatalogCell } from "./catalog-types";

defineProps<{ cell: CatalogCell; hidden?: boolean }>();
</script>

<template>
  <div class="ecell" :data-sc="cell.sc" :data-judged="cell.judged ? '' : undefined" :aria-hidden="hidden ? 'true' : undefined">
    <LevelPill v-if="cell.level" :level="cell.level" :unassessed="cell.unassessed" :unrun="cell.unrun" :quiet="cell.quiet" />
    <span v-else class="sub" title="Not in this scorecard's scope">not in scope</span>
  </div>
</template>
