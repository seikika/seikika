<script setup lang="ts">
/**
 * Identify which publications supplied records and investigate unavailable sources.
 * @pageId federation.sources
 * @audience steward
 * @task inspect-publications
 * @alternative catalog - The catalog groups records by type.
 */
/**
 * Check the records and limits of a single publication.
 * @pageId federation.source
 * @audience steward
 * @task inspect-publication
 * @alternative federation.sources - The directory compares sources across the federation.
 */
import { computed } from "vue";
import { fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";
import type { Route } from "../lib/routes";
import { kindTitle } from "../lib/kind-title";
import { fieldLabel } from "../lib/kind-display";
import { compare, count, entityPath, facets, includes, link, paginate, publication, type Directory } from "../lib/federation-directory";
import { directoryQuery } from "../lib/directory-query";
import DirectorySearch from "./DirectorySearch.vue";
import DirectoryPager from "./DirectoryPager.vue";
import PracticeBar from "./PracticeBar.vue";

const props = defineProps<{ index: Directory; data: CatalogReport; route: Route }>();
const query = computed(() => props.route.query ?? {});
const sources = computed(() => !!query.value.source || query.value.view === "sources" || query.value.view === "map");
const source = computed(() => props.index.sources.find(([k]) => k === query.value.source)?.[1]);
const path = computed(() => sources.value ? "overview" : props.route.kind ? "catalog/"+encodeURIComponent(props.route.kind) : "catalog");
const {text, page, change} = directoryQuery(() => path.value, () => query.value);
const records = computed(() => {
  if (sources.value) return props.index.bySource.get(query.value.source || "") ?? [];
  if (props.route.kind) return props.index.inventory.find(g => g.kind === props.route.kind)?.rows ?? [];
  return [...props.index.subjects.values()];
});
const choices = computed(() => [...facets(records.value)].filter(([,values]) =>
  values.size < records.value.length && ![...values].some(v => ["pass","fail","unknown"].includes(v))).slice(0,4));
const comparisons = computed(() => props.index.groups.filter(g =>
  g.kind === props.route.kind && g.items.length > 1 && g.items.some(item =>
    !query.value.focus || !query.value.group || item.fields[query.value.group] === query.value.focus)));
const matches = computed(() => records.value.filter(r =>
  (!query.value.group || !query.value.focus || r.fields[query.value.group] === query.value.focus) &&
  (!text.value || includes(query.value.view === "names" ? r.label : [r.label,kindTitle(props.data,r.kind),...Object.values(r.fields)].join(" "),text.value)))
  .sort((a,b) => a.label.localeCompare(b.label)));
const results = computed(() => paginate(matches.value,page.value));
const publications = computed(() => props.index.sources.filter(([key,s]) =>
  includes([s.title,s.name,key,s.digest,s.commit].join(" "),text.value)));
const listed = computed(() => paginate(publications.value,page.value));
</script>

<template>
  <div v-if="sources && !query.source">
    <h2>Report sources</h2>
    <p class="fd-lead">Inspect a publication, its records and its revision. A linked report may be an external observation.</p>
    <DirectorySearch v-model="text" label="Search sources or revisions" />
    <p role="status">{{ publications.length }} of {{ plural(index.sources.length,"source") }} including the parent when in scope</p>
    <a v-for="[key,s] in listed.rows" :key="key" :href="publication(key)" class="fd-row">
      <strong>{{ s.title }}</strong>
      <span>{{ s.error ? 'Unavailable' : s.local ? 'Parent' : 'Linked' }}</span>
      <span>{{ plural(index.bySource.get(key)?.length || 0,"record") }} · {{ s.commit ? 'Commit ' + s.commit.slice(0,12) : s.digest ? 'Artifact ' + s.digest.slice(0,12) : 'No revision supplied' }}</span>
    </a>
    <DirectoryPager :pager="listed" :change="change" />
  </div>
  <div v-else>
    <template v-if="query.source">
      <p class="fd-overline"><a :href="link('overview',{view:'sources'})">All sources</a> / {{ source?.local ? 'Parent' : 'Publication' }}</p>
      <h2>{{ source?.title || "Publication unavailable" }}</h2>
      <p class="fd-small">This identifies a report, not the person who collected the evidence. The observer is unverified.</p>
      <div v-if="source" class="fd-panel" :data-publication="query.source" aria-current="true">
        <p v-if="source.error">{{ source.error }}</p>
        <p v-if="source.commit">Commit <code>{{ source.commit }}</code></p>
        <p v-if="source.digest">Artifact SHA-256 <code>{{ source.digest }}</code></p>
        <p v-if="source.snapshot">Report snapshot {{ source.snapshot }}</p>
        <a v-if="!source.error" :href="link('overview',{scope:query.source})">Inspect only this source →</a>
      </div>
    </template>
    <template v-else>
      <h2>{{ route.kind ? kindTitle(data,route.kind) : 'Catalog' }}</h2>
      <p v-if="route.kind" class="fd-lead">{{ data.kinds?.[route.kind]?.description }}</p>
      <nav class="fd-choices" aria-label="Type of record">
        <a :href="link('catalog',{scope:query.scope || ''})" :aria-current="!route.kind ? 'page' : undefined">All records</a>
        <a v-for="k in index.inventory" :key="k.kind" :href="link('catalog/'+encodeURIComponent(k.kind),{scope:query.scope || ''})"
           :aria-current="k.kind === route.kind ? 'page' : undefined">{{ k.title }} · {{ k.rows.length }}</a>
      </nav>
    </template>
    <DirectorySearch v-if="records.length > 1" v-model="text" :label="query.view === 'names' ? 'Search names' : 'Search records and their fields'" />
    <p v-if="query.view === 'names'"><a :href="change({view:''})">Include other record fields</a></p>
    <div v-if="route.kind" class="fd-facets">
      <nav v-for="[name,values] in choices" :key="name" class="fd-choices" :aria-label="fieldLabel(name)">
        <strong>{{ fieldLabel(name) }}</strong>
        <a v-for="value in values" :key="value" :href="change({group:name,focus:value})"
           :aria-current="query.group === name && query.focus === value ? 'true' : undefined">{{ value }}</a>
      </nav>
    </div>
    <aside v-if="route.kind && comparisons.length && !text" class="fd-links">
      <strong>Compare {{ query.focus || 'checks' }}</strong>
      <a v-for="g in comparisons.slice(0,8)" :key="JSON.stringify([g.items[0].card,g.key])"
         :href="compare(g,{scope:query.scope || '',group:query.group || '',focus:query.focus || ''})">{{ g.title }} →</a>
    </aside>
    <div class="fd-between">
      <p role="status">{{ fmt(matches.length) }} of {{ plural(records.length,"record") }}</p>
      <a v-if="query.focus || text" :href="change({group:'',focus:'',q:''})">Reset filters</a>
    </div>
    <p v-if="results.rows.some(row => row.findings.length)" class="fd-small">Each bar shows the share of this record’s checks by outcome. Different records can have different checks.</p>
    <a v-for="row in results.rows" :key="row.id" class="fd-row" :href="link(entityPath(row.id))">
      <strong>{{ row.label }}</strong>
      <span>{{ kindTitle(data,row.kind) }}<small v-if="row.findings.length">{{ plural(row.findings.length,"check") }}</small></span>
      <PracticeBar v-if="row.findings.length" :counts="count(row.findings.map(f => f.item))" />
      <span v-else>No check results</span>
    </a>
    <DirectoryPager :pager="results" :change="change" />
  </div>
</template>
