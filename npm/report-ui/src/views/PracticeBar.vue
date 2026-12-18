<script setup lang="ts">
import { states, type State } from "../lib/practices";
import { labels } from "../lib/federation-directory";
defineProps<{ counts: Record<State,number> }>();
</script>

<template>
  <div class="fd-distribution">
    <div class="fd-bar" aria-hidden="true">
      <i v-for="s in states" :key="s" :data-state="s" :style="{flex:counts[s]}" />
    </div>
    <div class="fd-key">
      <template v-for="s in states" :key="s">
        <span v-if="counts[s]"><i :data-state="s" />{{ counts[s] }} {{ labels[s].toLowerCase() }}</span>
      </template>
    </div>
  </div>
</template>
