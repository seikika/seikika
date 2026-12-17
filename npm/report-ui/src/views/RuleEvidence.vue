<script setup lang="ts">
import { computed } from "vue";
import { directInput, reference } from "../lib/federation-directory";
import { fieldLabel } from "../lib/kind-display";
import type { Practice, Result } from "../lib/practices";
import ObservationFields from "./ObservationFields.vue";

const props = defineProps<{ group: Pick<Practice,"rule"|"when">; item: Result; compact?: boolean }>();
const input = computed(() => directInput(props.group,props.item));
const unknownInput = computed(() => props.item.state === "skipped" && input.value?.value === "unknown");
const evidence = computed(() => props.item.evidence
  .filter(text => text !== input.value?.value && text !== props.item.label && (text.length <= 140 || reference(text)))
  .map(text => ({text, link:reference(text)})));
</script>

<template>
  <div>
    <p v-if="item.exception === 'unassessed'">No assessment was recorded for this judgment. It cannot establish a pass.</p>
    <p v-if="item.exception === 'waived'">This rule was waived. The waiver supplies no verdict on the work.</p>
    <p v-if="input && unknownInput">The source marked <strong>{{ fieldLabel(input.field) }}</strong> as “unknown” and skipped this check. It counts under <strong>Not evaluated</strong>.</p>
    <p v-else-if="input" class="fd-small">Reported input · <strong>{{ fieldLabel(input.field) }}</strong> · {{ input.value }}<span v-if="input.origin"> · Source <code>{{ input.origin }}</code></span></p>
    <p v-if="item.state === 'skipped' && !unknownInput">The source skipped this check. Evidence may be missing or outside its scope.</p>
    <details v-if="item.state === 'skipped' && group.when && !compact">
      <summary>When this check applies</summary>
      <code>{{ group.when }}</code>
    </details>
    <p v-if="!item.evidence.length && !compact" class="fd-small">The source supplied no separate evidence for this rule.</p>
    <p v-for="({text,link},i) in evidence" :key="i">
      <template v-if="link">Source link · <a :href="link.url" :title="link.url" rel="noreferrer">{{ link.label }}</a></template>
      <template v-else>{{ text }}</template>
    </p>
    <p v-if="evidence.length && evidence.every(e => e.link)" class="fd-small">A source link alone cannot verify this result independently.</p>
    <p v-if="!compact && item.state === 'fail' && group.rule.fix"><strong>Next step</strong> · {{ group.rule.fix }}</p>
    <details v-if="item.evidence.length">
      <summary>Original rule evidence · {{ item.evidence.length }}</summary>
      <p v-for="(text,i) in item.evidence" :key="i">{{ text }}</p>
    </details>
    <details v-if="!compact">
      <summary>Other record fields and links</summary>
      <p>These belong to the whole record. A linked file may concern a different check.</p>
      <ObservationFields :fields="item.fields" />
    </details>
  </div>
</template>
