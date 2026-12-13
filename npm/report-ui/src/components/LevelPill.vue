<script setup lang="ts">
/**
 * A level that may not hold is drawn hollow everywhere, with the reason beside it (`levelPill`).
 * `quiet` keeps the outline but drops the tag's glyph, for a column whose header already says it once.
 */
import { computed } from "vue";
import LevelBadge from "./LevelBadge.vue";
import { plural } from "../lib/words";

const props = defineProps<{ level: string; unassessed?: boolean; unrun?: readonly string[] | null; quiet?: boolean }>();
const vacuous = computed(() => props.unassessed ? "unjudged" : props.unrun?.length ? "unrun" : "");
const qualification = computed(() => props.unassessed
  ? "not assessed"
  : "Provisional · " + plural(props.unrun?.length ?? 0, "missing check result"));
const why = computed(() => {
  const unrun = props.unrun ?? [];
  return props.unassessed
    ? "No agent has assessed this entity, so its agent-judged rules have nothing to read: this level is provisional"
    : plural(unrun.length, "check") + " this level needs " + (unrun.length === 1 ? "was" : "were") + " not run in this build (" + unrun.join(", ") + "): the level holds only if " + (unrun.length === 1 ? "it passes" : "they pass");
});
</script>

<template>
  <LevelBadge v-if="!vacuous" :level="level" />
  <span v-else class="pillwrap" :title="why"><LevelBadge :level="level" :vacuous="vacuous" :label="'level ' + level + ', ' + qualification" /><span
    :class="['unassessed-tag', quiet ? 'quiet' : '', unassessed ? '' : 'unrun']" aria-hidden="true"><span v-if="!quiet && unassessed" class="vhatch" aria-hidden="true"></span>{{ qualification }}</span></span>
</template>
