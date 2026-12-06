<script setup lang="ts">
/** A standard's links, naming where they lead so a package's docs are not passed off as the portal's own (`refs`). */
import { computed } from "vue";

const props = withDefaults(defineProps<{ links: readonly { url?: string | null; title?: string | null }[] | null | undefined; lead?: string | false }>(), { lead: "Further reading" });
const safe = computed(() => (props.links || []).filter(l => l && /^https?:\/\//.test(l.url || "")).map(l => {
  // A title that leads with a decision id reads as its claim; the id stays in the hover text.
  const m = /^(D\d+|D0[0-9A-Z]{20,}) (.+)$/.exec(l.title || "");
  return { url: l.url as string, text: m ? "Decision: " + m[2] : l.title || l.url, title: m ? m[1] + ": " + m[2] : undefined };
}));
const sources = computed(() => Array.from(new Set(safe.value.map(l => {
  const u = /^https?:\/\/([^/]+)\/?([^/]*)\/?([^/]*)/.exec(l.url) || [];
  return u[1] === "github.com" && u[2] && u[3] ? u[2] + "/" + u[3] : u[1] || "";
}))));
</script>

<template>
  <span v-if="safe.length" class="refs"><span v-if="lead !== false" class="sub">{{ lead + (sources.length === 1 && sources[0] ? ", from " + sources[0] : "") + ":" }}</span><a
    v-for="(l, i) in safe" :key="i" :href="l.url" target="_blank" rel="noopener" :title="l.title"><span>{{ l.text }}<span class="ext" aria-hidden="true">{{ " ↗" }}</span></span></a></span>
</template>
