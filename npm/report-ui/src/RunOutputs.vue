<script setup lang="ts">
/** What a run says it made, in the words of whoever wrote the action. */
import { computed } from "vue";
import { runOutputs, type Execution } from "./lib/run-progress";

const props = defineProps<{ run: Execution }>();
const made = computed(() => runOutputs(props.run));
</script>

<template>
  <div v-if="made.links.length || made.texts.length" class="run-outputs">
    <ul v-if="made.links.length" class="report-filters action-external-links" aria-label="Results">
      <li v-for="link in made.links" :key="link.href"><a :href="link.href" rel="noreferrer">{{ link.label }}</a></li>
    </ul>
    <dl v-if="made.texts.length">
      <template v-for="(item, at) in made.texts" :key="at"><dt>{{ item.title }}</dt><dd>{{ item.content }}</dd></template>
    </dl>
  </div>
</template>

<style scoped>
.run-outputs { margin-block: 1rem; }
.run-outputs dl { margin: 0; }
.run-outputs dt { font-weight: 600; }
.run-outputs dd { margin: .2rem 0 .85rem; max-width: 68ch; white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
