<script setup lang="ts">
import { computed } from "vue";
import { fieldLabel } from "../lib/kind-display";
import type { Fields } from "../lib/federation-directory";

const props = defineProps<{ fields: Fields; evidence?: string[] }>();
const entries = computed(() => Object.entries(props.fields).filter(([,v]) =>
  v != null && v !== "" && (!Array.isArray(v) || v.length)));
function lines(value: unknown) {
  return (Array.isArray(value) ? value : [value]).map(v => {
    const text = typeof v === "string" ? v : JSON.stringify(v);
    const url = text.match(/(?:^|\s)(https:\/\/[^\s]+)$/)?.[1];
    return { text: url ? text.slice(0, -url.length) : text, url };
  });
}
</script>

<template>
  <p v-for="(text,i) in evidence" :key="i">{{ text }}</p>
  <p v-if="!entries.length && !evidence?.length">No separate evidence was supplied for this observation.</p>
  <dl class="fd-facts">
    <div v-for="[key,value] in entries" :key="key">
      <dt>{{ fieldLabel(key) }}</dt>
      <dd v-for="(line,i) in lines(value)" :key="i">
        {{ line.text }}<a v-if="line.url" :href="line.url" rel="noreferrer">{{ line.url }}</a>
      </dd>
    </div>
  </dl>
</template>
