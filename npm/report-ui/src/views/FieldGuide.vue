<script setup lang="ts">
import { computed } from "vue";
import { entityPath, link, paginate, type Directory } from "../lib/federation-directory";
import { fieldGroups } from "../lib/field-guide";
import { fieldLabel } from "../lib/kind-display";
import { kindTitle } from "../lib/kind-title";
import type { Query } from "../lib/routes";
import { fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";
import DirectoryPager from "./DirectoryPager.vue";
import GuideFilter from "./GuideFilter.vue";

const props = defineProps<{data: CatalogReport; index: Directory; query: Query}>();
const columns = computed(() => fieldGroups(props.data,props.index));
const scope = computed(() => props.query.scope ?? "");
const current = computed(() => props.query.group ? columns.value.find(g =>
  g.kind === props.query.group && g.key === props.query.filter) : columns.value[0]);
const term = computed(() => props.query.q?.trim().toLowerCase() ?? "");
const entries = computed(() => [...current.value?.values ?? []]);
const values = computed(() => entries.value.filter(([value]) => value.toLowerCase().includes(term.value)));
const selection = computed(() => current.value?.values.get(props.query.focus ?? ""));
const matches = computed(() => (selection.value ?? []).filter(row => row.label.toLowerCase().includes(term.value))
  .sort((a,b) => a.label.localeCompare(b.label)));
const path = (params: Record<string,string> = {}) => link("overview",{view:"guide", scope:scope.value,
  group:current.value?.kind ?? "",filter:current.value?.key ?? "",...params});
const pageLink = (params: Record<string,string>) => path({...params,focus:props.query.focus ?? "",q:props.query.q ?? ""});
const pager = computed(() => paginate(matches.value,props.query.page));
const topics = computed(() => paginate(values.value,props.query.page));
</script>

<template>
  <p class="fd-overline">Software guide · {{ plural(index.subjects.size,"record") }}</p>
  <h2>What’s in these projects?</h2>
  <p>Explore terms repeated in a published list. Open a term to see the records that mention it and the evidence each source supplied.</p>
  <nav class="fd-links" aria-label="Inventory fields">
    <a v-for="c in columns" :key="c.kind + '/' + c.key" :href="path({group:c.kind,filter:c.key})"
       :aria-current="current === c ? 'true' : undefined">{{ kindTitle(data,c.kind) }} · {{ fieldLabel(c.key) }}</a>
    <a :href="link('catalog',{scope})">Browse all records →</a>
  </nav>
  <template v-if="current">
    <h3>{{ fieldLabel(current.key) }} · {{ kindTitle(data,current.kind) }}</h3>
    <p>{{ current.definition.description }}</p>
    <p class="fd-small">Each term counts once per record, even when a source mentions it twice.
      {{ fmt(current.observed) }} of {{ plural(current.population.length,"record") }} with this field supplied a nonempty list.
      Lists can overlap. Missing entries do not establish absence.</p>
    <template v-if="query.focus">
      <a :href="path()">← Back to all terms</a>
      <template v-if="selection">
        <h3>{{ query.focus }} · {{ fmt(selection.length) }} of {{ fmt(current.population.length) }}</h3>
        <GuideFilter :query="query" view="guide" label="Find a matching record" />
        <p role="status">{{ plural(matches.length,"record") }} matching</p>
        <a v-for="row in pager.rows" :key="row.id" class="fd-row" :href="link(entityPath(row.id),{scope})">
          <strong>{{ row.label }}</strong><span>{{ data.sources?.[row.source]?.title || row.source }}</span>
          <span>Read evidence and checks →</span>
        </a>
        <DirectoryPager :pager="pager" :change="pageLink" />
      </template>
      <p v-else role="status">That term has no published group in this scope.</p>
    </template>
    <template v-else>
      <GuideFilter :query="query" view="guide" label="Find a repeated term" />
      <p class="fd-small" role="status">{{ plural(values.length,"term") }} · Short labels in at least two records, most frequent first.</p>
      <a v-for="[value,rows] in topics.rows" :key="value" class="term" :href="path({focus:value})">
        <strong>{{ value }}</strong>
        <span class="term-meter" aria-hidden="true"><i :style="{width:100*rows.length/current.population.length+'%'}"></i></span>
        <span>{{ fmt(rows.length) }} of {{ fmt(current.population.length) }} →</span>
      </a>
      <DirectoryPager :pager="topics" :change="pageLink" />
    </template>
  </template>
  <p v-else>This scope has no matching group. Look for a described list with recurring terms and matching definitions across publishers.</p>
  <details>
    <summary>Where are actions and reviews of these standards?</summary>
    <p>This directory publishes observations. It offers no requests and provides no separate verdict on how well each standard was written or tested.
      <a :href="link('scorecards',{scope})">Inspect the published checks</a> or <a :href="link('overview',{scope,view:'sources'})">find their sources</a>.</p>
  </details>
</template>

<style scoped>
.term { display:grid; align-items:center; grid-template-columns:minmax(0,1fr) minmax(0,2fr) 8rem; gap:16px; padding:14px 0; border-top:1px solid var(--line); text-decoration:none; }
.term:hover { text-decoration:underline; }
.term-meter { display:block; height:14px; border-radius:6px; background:var(--color-tint); overflow:hidden; }
.term-meter i { display:block; background:currentColor; height:100%; }
.term span:last-child { text-align:right; font-variant-numeric:tabular-nums; }
details { margin-top:24px; }
@container directory (max-width:560px) {
  .term { grid-template-columns:minmax(0,1fr) auto; gap:8px; }
  .term-meter { grid-area:2/1/3/3; height:9px; }
}
</style>
