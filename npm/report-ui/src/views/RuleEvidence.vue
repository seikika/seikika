<script setup lang="ts">
import { computed } from "vue";
import { directInput } from "../lib/federation-directory";
import { fieldLabel } from "../lib/kind-display";
import type { Practice, Result } from "../lib/practices";
import ObservationFields from "./ObservationFields.vue";

const props = defineProps<{ group: Practice; item: Result }>();
const input = computed(() => directInput(props.group,props.item));
</script>

<template>
  <div>
    <p v-if="input"><strong>{{ fieldLabel(input.field) }}</strong> · {{ input.value }}</p>
    <p v-if="item.state === 'skipped' && group.when">Eligibility · <code>{{ group.when }}</code></p>
    <p v-if="!item.evidence.length" class="fd-small">The source supplied no separate evidence for this rule.</p>
    <p v-for="(e,i) in item.evidence" :key="i">{{ e }}</p>
    <details>
      <summary>Other record fields and links</summary>
      <p>These belong to the whole record. A linked file may concern a different check.</p>
      <ObservationFields :fields="item.fields" />
    </details>
  </div>
</template>
