<script setup lang="ts">
import { computed } from "vue";
import { fieldLabel } from "../lib/kind-display";
import { reference, type Fields } from "../lib/federation-directory";

const props = defineProps<{ fields: Fields }>();
const entries = computed(() => Object.entries(props.fields).filter(([,v]) =>
  v != null && v !== "" && (!Array.isArray(v) || v.length)));
function lines(value: unknown) {
  return (Array.isArray(value) ? value : [value]).map(v => {
    const text = typeof v === "string" ? v : JSON.stringify(v);
    const url = reference(text.match(/(?:^|\s)(https:\/\/[^\s]+)$/)?.[1] || "");
    const date = text.match(/^(\d{4}-\d{2}-\d{2}) · /)?.[1];
    const body = url ? text.slice(0, -url.url.length) : text;
    return { text: date ? body.slice(13) : body, url, date };
  });
}
</script>

<template>
  <p v-if="!entries.length">No separate evidence was supplied for this observation.</p>
  <dl class="fd-facts">
    <div v-for="[key,value] in entries" :key="key">
      <dt>{{ fieldLabel(key) }}</dt>
      <dd v-for="(line,i) in lines(value)" :key="i" :class="{'fd-dated':line.date}">
        <time v-if="line.date" :datetime="line.date">{{ line.date }}</time>
        {{ line.text }}<a v-if="line.url" :href="line.url.url" :title="line.url.url" rel="noreferrer">{{ line.url.label }}</a>
      </dd>
    </div>
  </dl>
</template>
