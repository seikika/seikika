<script setup lang="ts">
import { computed } from "vue";
import { plural } from "../lib/words";
import type { CatalogReport } from "../types";
import type { Query, Route } from "../lib/routes";
import { kindTitle } from "../lib/kind-title";
import { searchPractices, type Practice } from "../lib/practices";
import { compare, directory, entityPath, includes, link, paginate } from "../lib/federation-directory";
import { directoryQuery } from "../lib/directory-query";
import PracticeResults from "./PracticeResults.vue";
import PracticeBar from "./PracticeBar.vue";
import DirectorySearch from "./DirectorySearch.vue";
import DirectoryPager from "./DirectoryPager.vue";
import FederationCatalog from "./FederationCatalog.vue";
import FederationSubject from "./FederationSubject.vue";
import PracticeDefinition from "./PracticeDefinition.vue";
import "./federation.css";

const props = defineProps<{data: CatalogReport; query?: Query; route?: Route}>();
const query = computed(() => props.query ?? {});
const scope = computed(() => query.value.scope || "");
const index = computed(() => directory(props.data,scope.value));
const catalog = computed(() => props.route?.mode === "catalog" || query.value.source || ["map","sources"].includes(query.value.view || ""));
const checks = computed(() => props.route?.mode === "scorecards" || query.value.view === "practices");
const subject = computed(() => index.value.subjects.get(props.route?.id ?? ""));
const definition = computed(() => props.route?.name || props.route?.scorecard);
const { text, change, page } = directoryQuery(() => props.route?.mode === "scorecards" ? "scorecards" : "overview", () => query.value);
const missing = computed(() => index.value.sources.filter(([,s]) => s.error).length);
const active = computed(() => query.value.card && searchPractices(index.value.groups, query.value.filter || "").find(g =>
  g.key === query.value.rule && g.items.some(item => item.card === query.value.card)) || undefined);
const results = computed(() => searchPractices(index.value.groups,text.value || query.value.filter || ""));
const visible = computed(() => paginate(results.value,page.value));
const records = computed(() => text.value.trim() ? [...index.value.subjects.values()]
  .filter(s => includes(s.label,text.value)).sort((a,b) => a.label.length - b.label.length) : []);
const open = (group: Practice) => compare(group,{ scope:scope.value, filter:text.value || query.value.filter || "" });
const indexLink = computed(() => link("overview",{view:"practices",scope:scope.value,q:query.value.filter || ""}));
const highlights = computed(() => {
  const sorted = (key: "pass" | "fail" | "skipped") =>
    [...index.value.groups].sort((a,b) => b.counts[key]-a.counts[key])[0];
  return (["fail","pass","skipped"] as const).map(key => ({key,g:sorted(key)})).filter(({key,g}) => g?.counts[key]);
});
const linked = computed(() => index.value.sources.filter(([,s]) => !s.local).length);
const captions = {fail:"Most failures",pass:"Most passes",skipped:"Most skipped"};
</script>

<template>
  <div class="fd" data-focus>
    <div v-if="scope" class="fd-scope">Showing only {{ data.sources?.[scope]?.title }} · <a :href="link('overview')">Return to whole federation</a></div>
    <div v-if="missing" class="fd-scope">{{ missing }} unavailable. <a :href="link('overview',{view:'sources'})">Inspect sources</a></div>
    <FederationCatalog v-if="catalog && route" :index="index" :route="route" :data="data" />
    <FederationSubject v-else-if="subject" :key="subject.id" :index="index" :subject="subject" :data="data" :page="query.page" />
    <PracticeDefinition v-else-if="definition" :data="data" :index="index" :card="definition" :rule="route?.rule" :query="query" />
    <template v-else-if="query.card">
      <p><a :href="indexLink">← All published checks</a> <span v-if="query.filter"> · Matching “{{ query.filter }}”</span></p>
      <PracticeResults v-if="active" :key="JSON.stringify([query.card,query.rule])" :group="active" :query="query" :title="kindTitle(data,active.kind)" />
      <h2 v-else>This check has no results in the selected scope.</h2>
    </template>
    <template v-else>
      <div class="fd-intro">
        <div>
          <p class="fd-overline">{{ plural(linked,"linked publication") }} · {{ plural(index.groups.length,"check") }}</p>
          <h2>{{ checks ? 'Compare published checks' : 'What did the checks find?' }}</h2>
        </div>
        <DirectorySearch v-model="text" label="Search checks and sources" placeholder="Find a record, check or source" />
      </div>
      <template v-if="!text && !checks">
        <div class="fd-grid">
          <a v-for="k in index.inventory" :key="k.kind" class="fd-tile" :href="link('catalog/'+encodeURIComponent(k.kind),{scope})">
            <span>{{ k.title }} <span aria-hidden="true">→</span></span>
            <strong>{{ k.rows.length }}</strong>
            <small>{{ k.description }}</small>
          </a>
        </div>

        <div v-if="highlights.length" class="fd-highlights">
          <a v-for="{key,g} in highlights" :key="key" :href="compare(g,{scope,outcome:key})">
            <b><i :data-state="key" />{{ captions[key] }}</b>
            <strong>{{ g.counts[key] }} / {{ g.items.length }}</strong>
            <div class="fd-scale" aria-hidden="true"><i :data-state="key" :style="{width:(100*g.counts[key]/g.items.length)+'%'}" /></div>
            <span>{{ g.title }}</span>
            <small>{{ kindTitle(data,g.kind) }} →</small>
          </a>
        </div>
        <p v-if="highlights.length" class="fd-small">Largest counts per outcome. One publication can cover several records. This snapshot covers only listed records. The observer is unverified.</p>
      </template>
      <template v-if="text">
        <div class="fd-between"><h3>{{ records.length > 6 ? 'Showing 6 of ' : '' }}{{ plural(records.length,"matching record") }}</h3>
          <a v-if="records.length" :href="link('catalog',{scope,q:text,view:'names'})">See all matches →</a></div>
        <div class="fd-links">
          <a v-for="s in records.slice(0,6)" :key="s.id" :href="link(entityPath(s.id))">{{ s.label }} · {{ kindTitle(data,s.kind) }}</a>
        </div>
      </template>
      <p v-if="query.filter">Filtered to “{{ query.filter }}” · <a :href="indexLink">All checks</a></p>
      <div class="fd-between"><h3>{{ checks ? 'Results by check' : 'Published checks' }}</h3>
        <span role="status">{{ results.length }} of {{ plural(index.groups.length,"check") }}</span></div>
      <p class="fd-small">Only matching definitions are combined. Pass and fail describe the published rule. Unknown means no verdict. Not evaluated means the source skipped the check.</p>
      <a v-for="g in visible.rows" :key="JSON.stringify([g.items[0].card,g.key])" class="fd-row" :href="open(g)">
        <strong>{{ g.title }}</strong>
        <span>{{ kindTitle(data,g.kind) }} · {{ g.items.length }}</span>
        <PracticeBar :counts="g.counts" />
      </a>
      <DirectoryPager :pager="visible" :change="change" />
      <p v-if="!results.length">No checks match. Try a shorter search or <a :href="link('overview')">see the whole federation</a>.</p>
      <p v-if="!route"><a :href="link('overview',{view:'full',scope})">Full overview</a></p>
    </template>
  </div>
</template>
