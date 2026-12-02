<script setup lang="ts">
import { ROLE, ROLE_ICON, type StandardRole } from "./standard-role";

/** Shows whether a scorecard or rule rates the work or rates a standard. */
interface Props {
  /**
   * `standard` rates catalog work. `meta` rates a standard.
   * The word is the cue. The icon repeats it. Medal color stays the level.
   */
  role: StandardRole;
}
defineProps<Props>();
</script>

<template>
  <span :class="['sk-role', role === 'meta' ? 'sk-role-meta' : 'sk-role-standard']">
    <svg v-if="role === 'standard'" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
      <path v-bind="ROLE_ICON.standard[0].attrs" />
    </svg>
    <svg v-else width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
      <rect v-bind="ROLE_ICON.meta[0].attrs" />
      <path v-bind="ROLE_ICON.meta[1].attrs" />
    </svg>
    <span>{{ ROLE[role].label }}</span>
    <span class="sk-sr">. {{ ROLE[role].detail }}</span>
  </span>
</template>
