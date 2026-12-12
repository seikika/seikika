<script setup lang="ts">
/** A level as a pill (`badge`). `vacuous` adds the hatched or dotted glyph of a level that may not hold. */
import { computed } from "vue";
import { LEVEL_NOTE, ONLY_LEVEL, fill, ink } from "../lib/levels";

const props = defineProps<{
  level: string;
  /** `unjudged`: no agent has assessed it; `unrun`: checks it needs were not run in this build. */
  vacuous?: "unjudged" | "unrun" | "";
  /** Replaces the accessible name. */
  label?: string;
  /** Replaces the hover text, which defaults to the level's own note. */
  title?: string;
}>();
const only = computed(() => ONLY_LEVEL.has(props.level));
const aria = computed(() => props.label ?? (props.level === "skipped" ? "not in this scorecard's scope" : "level " + props.level + (only.value ? ", its scorecard's only and top level" : "")));
</script>

<template>
  <!-- Expose the dot, level and qualification as one named graphic. -->
  <span role="img" :class="['lvl', level, vacuous ? 'vacuous' : '', vacuous || '']" :style="{ '--fill': fill(level), '--ink': ink(level) }"
    :aria-label="aria" :title="title ?? LEVEL_NOTE[level]"><i></i>{{ level === "skipped" ? "not in scope" : level }}<span v-if="only" class="lvl-top" aria-hidden="true">{{ " ✓ top" }}</span><span v-if="vacuous === 'unjudged'" class="vhatch" aria-hidden="true"></span><span v-else-if="vacuous === 'unrun'" class="vglyph" aria-hidden="true">{{ " ◌" }}</span></span>
</template>
