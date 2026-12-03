<script setup lang="ts">
/** The key under a level bar: each part's swatch, count and level (`legendEl`). */
import type { Part } from "../lib/bars";
import { fill } from "../lib/levels";
import { fmt } from "../lib/words";

defineProps<{ parts: readonly (Part & { label?: string })[] }>();
</script>

<template>
  <div class="legend">
    <span v-for="(p, i) in parts" :key="i">
      <template v-if="p.level === 'skipped'"><b>{{ fmt(p.n) }}</b>{{ " not in scope" }}</template>
      <template v-else-if="p.level === 'unscored'"><span class="dot unscored"></span><b>{{ fmt(p.n) }}</b>{{ " not scored" }}</template>
      <template v-else><span :class="'dot' + (p.hollow ? ' hatch' : p.unrun ? ' dots' : '')"
        :style="p.hollow || p.unrun ? { '--seg': fill(p.level) } : { background: fill(p.level) }"></span><b>{{ fmt(p.n) }}</b>{{ " " + (p.label || p.level) + (p.hollow ? " not assessed" : p.unrun ? " ◌ provisional" : "") }}</template>
    </span>
  </div>
</template>
