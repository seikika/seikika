<script setup lang="ts">
import { computed } from "vue";
import type { CatalogReport } from "../types";
import { readingPath, type Entry } from "../lib/guide";

const props = defineProps<{data: CatalogReport; entries: Entry[]; scope?: string}>();
const tour = computed(() => readingPath(props.data,props.entries,props.scope));
</script>

<template>
  <div v-if="tour" class="reading" role="region" aria-labelledby="reading-title">
    <small>{{ tour.attribution }}</small>
    <h3 id="reading-title">{{ tour.title }}</h3>
    <p>Suggested reading order · Follow the records to see what was measured.</p>
    <ol>
      <li v-for="(step,i) in tour.steps" :key="i">
        <div class="step"><span aria-hidden="true">{{ i+1 }}</span><strong>{{ step.title }}</strong></div>
        <p>{{ step.note }}</p>
        <a :href="step.href">{{ step.entry.path || step.entry.label }}</a>
        <a v-if="step.source" :href="step.source.url" :aria-label="'Read source for ' + step.title" rel="noreferrer">Read source ↗</a>
      </li>
    </ol>
  </div>
</template>

<style scoped>
.reading { padding:clamp(16px,3cqi,28px); margin-block:1rem; border-radius:16px; color:#f4f8f5; background:#182822; }
h3 { font-size:clamp(20px,3cqi,28px); color:inherit; font-weight:650; line-height:1.2; letter-spacing:-.02em; text-transform:none; margin:.4rem 0; }
small,p { font-size:14px; line-height:1.5; color:#d0ddd5; margin:0; }
ol { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); padding:0; list-style:none; margin:1.3rem 0 0; }
li { min-width:0; display:flex; flex-direction:column; padding-right:14px; position:relative; }
.step { display:flex; flex-direction:column; gap:.75rem; }
.step span { display:grid; place-items:center; width:32px; height:32px; background:#a3f5c9; color:#143325; border-radius:50%; font-weight:750; }
li:not(:last-child)::after { content:""; position:absolute; border-top:2px dotted #6eaa8c; inset:15px 8px auto 40px; }
li p { margin-block:.5rem; flex:1; }
a { color:#a3f5c9; font-size:14px; min-height:32px; line-height:1.45; padding-block:5px; }
a:hover { color:white; }
a:focus-visible { outline:2px solid white; }
@container (max-width:760px) {
  ol { display:block; }
  li { display:block; padding:0 0 1rem 46px; }
  li:last-child { padding-bottom:0; }
  li:not(:last-child)::after { border:0; border-inline-start:2px dotted #6eaa8c; inset:38px auto 6px 15px; }
  .step { min-height:32px; justify-content:center; }
  .step span { position:absolute; top:0; left:0; }
  a { display:inline-block; margin-right:8px; max-width:100%; }
}
@media print { .reading { background:white; border:1px solid; } .reading,.reading * { color:black; } }
</style>
