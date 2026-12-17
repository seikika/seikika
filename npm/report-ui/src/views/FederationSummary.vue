<script setup lang="ts">
/**
 * Compare the same published practices across projects with different evidence coverage.
 * @pageId overview.practices
 * @audience maintainer
 * @task compare-practices
 * @alternative scorecards - The scorecard index starts from a single index of standards.
 */
import { computed } from "vue";
import PublicationComparison from "./PublicationComparison.vue";
import { comparisonPage } from "../model/comparison";
import { flaggedSources, publications } from "../model/subjects";
import { chooseSource } from "../lib/publication-comparison";
import { plural } from "../lib/words";
import type { CatalogReport } from "../types";
import type { Query, Route } from "../lib/routes";
import { kindTitle } from "../lib/kind-title";
import { searchPractices, type Practice } from "../lib/practices";
import { fieldLabel } from "../lib/kind-display";
import { breakdown, initialGroup, compare, directory, entityPath, includes, link, paginate } from "../lib/federation-directory";
import { directoryQuery } from "../lib/directory-query";
import PracticeResults from "./PracticeResults.vue";
import OutcomeHighlights from "./OutcomeHighlights.vue";
import PracticeBar from "./PracticeBar.vue";
import DirectorySearch from "./DirectorySearch.vue";
import DirectoryPager from "./DirectoryPager.vue";
import FieldGuide from "./FieldGuide.vue";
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
const subject = computed(() => props.route?.id ? index.value.subjects.get(props.route.id) : undefined);
const definition = computed(() => props.route?.name || props.route?.scorecard);
const { text, change, page } = directoryQuery(() => props.route?.mode === "scorecards" ? "scorecards" : "overview", () => query.value);
const flagged = computed(() => flaggedSources(props.data,scope.value));
const missing = computed(() => publications(props.data,scope.value).filter(([,s]) => s.error).length);
const pairing = computed(() => query.value.left !== undefined || query.value.right !== undefined);
const pair = computed(() => pairing.value ? comparisonPage(props.data,query.value) : undefined);
const candidates = computed(() => searchPractices(index.value.groups, query.value.filter || ""));
const active = computed(() => query.value.card && candidates.value.find(g =>
  g.key === query.value.rule && g.items.some(item => item.card === query.value.card)) || undefined);
const results = computed(() => searchPractices(index.value.groups,text.value || query.value.filter || ""));
// Keep the unit of comparison with the question, before the reader chooses a check.
const visible = computed(() => {
  const sorted = [...results.value].sort((a,b) => kindTitle(props.data,a.kind).localeCompare(kindTitle(props.data,b.kind)));
  const pager = paginate(sorted,page.value);
  const rows = pager.rows.map(g => {
    const field = initialGroup(g.items);
    const buckets = field ? breakdown(g.items,field) : [];
    return { g, field, buckets:buckets.length <= 6 ? buckets : [] };
  });
  return { ...pager, rows };
});
const records = computed(() => text.value.trim() ? [...index.value.subjects.values()]
  .filter(s => includes(s.label,text.value)).sort((a,b) => a.label.length - b.label.length) : []);
const open = (group: Practice, options: Record<string,string> = {}) => compare(group,{ ...options, scope:scope.value, filter:text.value || query.value.filter || "" });
const indexLink = computed(() => link("overview",{view:"practices",scope:scope.value,q:query.value.filter || ""}));
const outcomes = ["fail","pass","skipped","unknown"] as const;
const linked = computed(() => index.value.sources.filter(([,s]) => !s.local).length);
const captions = {fail:"Most failures",pass:"Most passes",skipped:"Most skipped",unknown:"Most unknown"};
</script>

<template>
  <div class="fd" data-focus>
    <div v-if="scope" class="fd-scope">Showing only {{ data.sources?.[scope]?.title }} · <a :href="link('overview')">Return to whole federation</a></div>
    <div v-if="missing" class="fd-scope">{{ missing }} unavailable. <a :href="link('overview',{view:'sources'})">Inspect sources</a></div>
    <div v-if="(route || query.view) && !pairing && !catalog && !subject && !definition && flagged.length" class="fd-scope">
      {{ plural(flagged.length,'publication') }} in this scope affected by stale data or refresh issues.
      <a :href="chooseSource('',scope)">Inspect sources →</a>
    </div>
    <FieldGuide v-if="query.view === 'guide' && route" :data="data" :index="index" :query="query" />
    <FederationCatalog v-else-if="catalog && route" :index="index" :route="route" :data="data" />
    <FederationSubject v-else-if="subject" :key="subject.id" :index="index" :subject="subject" :data="data" :page="query.page" />
    <PracticeDefinition v-else-if="definition" :data="data" :index="index" :card="definition" :rule="route?.rule" :query="query" />
    <div v-else-if="pairing && !pair">
      <h2>Comparison unavailable</h2>
      <p>Choose two different publications available in this scope. No results were substituted.</p>
      <a :href="chooseSource('',scope)">Choose publications</a>
    </div>
    <PublicationComparison v-else-if="pair" :pair="pair" :data="data" :query="query" />
    <template v-else-if="query.card">
      <p><a :href="indexLink">← All published checks</a> <span v-if="query.filter"> · Matching “{{ query.filter }}”</span></p>
      <PracticeResults v-if="active" :data="data" :key="JSON.stringify([query.card,query.rule])" :group="active" :query="query" :title="kindTitle(data,active.kind)" />
      <h2 v-else>This check has no results in the selected scope.</h2>
    </template>
    <template v-else>
      <div class="fd-intro">
        <div>
          <p class="fd-overline">{{ plural(linked,"linked publication") }} · {{ plural(index.groups.length,"check") }}</p>
          <p class="fd-small">Listed records only · Observer identity unverified</p>
          <h2>{{ checks ? 'Compare published checks' : 'What did the checks find?' }}</h2>
        </div>
        <DirectorySearch v-model="text" label="Search checks and sources" placeholder="Find a record, check or source" />
      </div>
      <a v-if="index.sources.length > 1" class="fd-compare" :href="chooseSource('',scope)">Compare two publications →</a>
      <template v-if="!text && !checks">
        <a v-if="route" :href="link('overview',{view:'guide',scope})">Software guide · Explore terms shared across projects →</a>
        <div class="fd-grid">
          <a v-for="k in index.inventory" :key="k.kind" class="fd-tile" :href="link('catalog/'+encodeURIComponent(k.kind),{scope})">
            <span>{{ k.title }} <span aria-hidden="true">→</span></span>
            <strong>{{ k.rows.length }}</strong>
            <small>{{ k.description }}</small>
          </a>
        </div>

        <OutcomeHighlights :rows="index.groups" :outcomes="outcomes" :labels="captions"
          :count="(g,k) => g.counts[k]" :total="g => g.items.length" :title="g => g.title"
          :href="(g,k) => compare(g,{scope,outcome:k})" :detail="g => kindTitle(data,g.kind)" />
        <details v-if="index.inventory.some(k => k.description)" class="fd-definitions">
          <summary>What counts as a record?</summary>
          <template v-for="k in index.inventory" :key="k.kind">
            <p v-if="k.description"><strong>{{ k.title }}</strong> · {{ k.description }}</p>
          </template>
        </details>
        <p v-if="index.groups.length" class="fd-small">Largest counts per outcome. One publication can cover several records. Skipped checks were not evaluated.</p>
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
      <div v-for="{g,field,buckets} in visible.rows" :key="JSON.stringify([g.items[0].card,g.key])" class="fd-question">
        <a class="fd-row" :href="open(g)">
          <strong><small>{{ kindTitle(data,g.kind) }} · {{ plural(g.items.length,"result") }}</small>{{ g.title }}</strong>
          <PracticeBar :counts="g.counts" />
        </a>
        <div v-if="field && buckets.length" class="fd-links">
          <span>{{ fieldLabel(field) }}</span>
          <a v-for="bucket in buckets" :key="bucket.name" :href="open(g,{group:field,focus:bucket.name || ''})">
            {{ bucket.name }} · {{ bucket.n }}<span class="sk-sr"> · {{ g.title }}</span>
          </a>
        </div>
      </div>
      <DirectoryPager :pager="visible" :change="change" />
      <p v-if="!results.length">No checks match. Try a shorter search or <a :href="link('overview')">see the whole federation</a>.</p>
      <p v-if="!route"><a :href="link('overview',{view:'full',scope})">Full overview</a></p>
    </template>
  </div>
</template>
