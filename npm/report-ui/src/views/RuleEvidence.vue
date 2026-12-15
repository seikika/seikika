<script setup lang="ts">
import { computed } from "vue";
import { directInput, reference } from "../lib/federation-directory";
import { fieldLabel } from "../lib/kind-display";
import type { Practice, Result } from "../lib/practices";
import ObservationFields from "./ObservationFields.vue";

const props = defineProps<{ group: Practice; item: Result; compact?: boolean }>();
const input = computed(() => directInput(props.group,props.item));
const evidence = computed(() => props.item.evidence
  .filter(text => text !== input.value?.value && text !== props.item.label)
  .map(text => ({text, link:reference(text)})));
</script>

<template>
  <div>
    <p v-if="input" class="fd-small">Reported input · <strong>{{ fieldLabel(input.field) }}</strong> · {{ input.value }}</p>
    <p v-if="item.state === 'skipped' && group.when && !compact">Eligibility · <code>{{ group.when }}</code></p>
    <p v-if="!item.evidence.length && !compact" class="fd-small">The source supplied no separate evidence for this rule.</p>
    <p v-for="({text,link},i) in evidence" :key="i">
      <template v-if="link">Source link · <a :href="link.url" :title="link.url" rel="noreferrer">{{ link.label }}</a></template>
      <template v-else>{{ text }}</template>
    </p>
    <p v-if="evidence.length && evidence.every(e => e.link)" class="fd-small">The report links to a source. It includes no further observations for this result.</p>
    <details v-if="item.evidence.length">
      <summary>Original rule evidence</summary>
      <p v-for="(text,i) in item.evidence" :key="i">{{ text }}</p>
    </details>
    <details v-if="!compact">
      <summary>Other record fields and links</summary>
      <p>These belong to the whole record. A linked file may concern a different check.</p>
      <ObservationFields :fields="item.fields" />
    </details>
  </div>
</template>
