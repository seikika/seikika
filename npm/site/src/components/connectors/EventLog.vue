<script setup lang="ts">
import { nextTick, ref, watch } from 'vue';

/** What the portal and the connector said to each other, newest last: wire lines (← from the
 * connector, → to it) and what Seikika did with them. */
export interface LogEntry { t: number; kind: string; text: string }
const props = defineProps<{ entries: LogEntry[]; wire?: boolean; label?: string }>();
const list = ref<HTMLElement>();
watch(() => props.entries.length, async () => {
  const el = list.value;
  if (!el) return;
  const atEnd = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
  await nextTick();
  if (atEnd) el.scrollTop = el.scrollHeight;
});
const shown = (e: LogEntry) => props.wire !== false || (e.kind !== 'line' && e.kind !== 'deliver');
</script>

<template>
  <ol ref="list" class="cx-log" :aria-label="label ?? 'Session log'" aria-live="polite" tabindex="0">
    <li v-for="(e, i) in entries.filter(shown)" :key="i" :data-k="e.kind">
      <span class="t">{{ (e.t / 1000).toFixed(2) }} s</span>
      <span class="k">{{ e.kind.replace('_', ' ') }}</span>
      <span class="x">{{ e.text }}</span>
    </li>
    <li v-if="!entries.length"><span /><span /><span class="x fed-muted">Nothing yet.</span></li>
  </ol>
</template>
