<script setup lang="ts">
import { computed } from "vue";
import type { CatalogReport } from "../types";
import type { Query } from "../lib/routes";
import { guideHref, scopedHref } from "../lib/guide";
import { fmt } from "../lib/words";
import { useWorkspace } from "../lib/workspace";

const props = defineProps<{ data: CatalogReport; query: Query; actions?: boolean; live?: boolean }>();
const definitions = computed(() => props.data.kinds?.Action?.reserved ? props.data.catalog.Action?.length : 0);
const offered = computed(() => props.data.actions ?? []);
const canRequest = computed(() => props.live && offered.value.some(a => !a.previewOnly && a.entities.length));
// A portal's own first page holds more than this, and its menu calls it Home.
const workspace = useWorkspace();
const current = (view: string) => props.query.view === view ? "page" : undefined;
</script>

<template>
  <nav class="journeys" aria-label="Explore this report">
    <a :href="guideHref('guide',query)" :aria-current="current('guide')">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m3 6 6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15M15 6v15"/></svg>
      Software guide
    </a>
    <a :href="scopedHref('overview',query.scope)" :aria-current="!actions && !query.view ? 'page' : undefined">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 19h16M6 15V9m6 6V4m6 11v-3"/></svg>
      {{ workspace() ? "Results" : "Overview" }}
    </a>
    <a :href="guideHref('standards',query)" :aria-current="current('standards')">
      <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="10" cy="10" r="7"/><path d="m15 15 6 6M7 10l2 2 4-4"/></svg>
      Review standards
    </a>
    <a :href="scopedHref('actions',query.scope)" :aria-current="actions ? 'page' : undefined">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m4 7 5 5-5 5m8 0h8"/></svg>
      {{ canRequest ? "Request actions" : offered.length ? "Preview actions" : definitions ? "Action definitions" : "Action availability" }}
      <span v-if="offered.length || definitions">{{ fmt(offered.length || definitions) }}</span>
    </a>
  </nav>
</template>

<style scoped>
.journeys { display:flex; flex-wrap:wrap; gap:4px; margin-block:0 14px; }
.journeys a { display:flex; align-items:center; justify-content:center; gap:7px; flex:1 1 auto; padding:8px; min-height:44px; background:var(--card); color:var(--fg); text-decoration:none; border:1px solid var(--line); border-radius:10px; font-size:15px; font-weight:600; }
.journeys a:is(:hover,[aria-current]) { background:var(--color-tint); border-color:currentColor; }
.journeys svg { width:19px; fill:none; stroke:currentColor; stroke-width:1.75; stroke-linecap:round; stroke-linejoin:round; }
.journeys span { font-variant-numeric:tabular-nums; color:var(--muted); }
@container (max-width:730px) { .journeys { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); } .journeys a { font-size:14px; padding:6px; gap:4px; } }
@media (max-width:480px) { .journeys { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); } .journeys a { font-size:14px; padding:4px; } .journeys svg { display:none; } }
@media print { .journeys { display:none; } }
</style>
