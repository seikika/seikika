<script setup lang="ts">
/** Federation findings about this entity's term or fields, naming visible sources only (`findings`). */
import { computed } from "vue";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const rank = { error: 0, warning: 1, info: 2 } as const;
const findings = computed(() => [...(props.ctx.data.views?.[props.ctx.id]?.findings ?? [])]
  .sort((a, b) => (rank[a.severity] ?? 3) - (rank[b.severity] ?? 3)));
</script>

<template>
  <ul class="entity-findings">
    <li v-for="(f, i) in findings" :key="i" :class="'finding-' + f.severity" :data-code="f.code">
      <span class="finding-severity">{{ f.severity }}</span> <code>{{ f.code }}</code>: {{ f.message }}
    </li>
  </ul>
</template>
