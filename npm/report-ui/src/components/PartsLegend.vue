<script setup lang="ts">
/**
 * The key under a level bar: each part's swatch, count and level (`legendEl`). With `hrefFor`, each
 * count links to the entities at its level, as the bar's segments do.
 */
import type { Part } from "../lib/bars";
import { fill } from "../lib/levels";
import { fmt } from "../lib/words";

defineProps<{
  parts: readonly (Part & { label?: string })[];
  /** The address listing the entities at a level, or undefined where there is none to open. */
  hrefFor?: (level: string, part: Part) => string | undefined;
}>();
</script>

<template>
  <div class="legend">
    <component :is="p.level !== 'skipped' && hrefFor?.(p.level, p) ? 'a' : 'span'" v-for="(p, i) in parts" :key="i" :href="p.level !== 'skipped' ? hrefFor?.(p.level, p) : undefined" :class="{ 'legend-link': p.level !== 'skipped' && hrefFor?.(p.level, p) }">
      <template v-if="p.level === 'skipped'"><b>{{ fmt(p.n) }}</b>{{ " not in scope" }}</template>
      <template v-else-if="p.level === 'unscored'"><span class="dot unscored"></span><b>{{ fmt(p.n) }}</b>{{ " not scored" }}</template>
      <template v-else><span :class="'dot' + (p.hollow ? ' hatch' : p.unrun ? ' dots' : '')"
        :style="p.hollow || p.unrun ? { '--seg': fill(p.level) } : { background: fill(p.level) }"></span><b>{{ fmt(p.n) }}</b>{{ " " + (p.label || p.level) + (p.hollow ? " not assessed" : p.unrun ? " ◌ provisional" : "") }}</template>
    </component>
  </div>
</template>
