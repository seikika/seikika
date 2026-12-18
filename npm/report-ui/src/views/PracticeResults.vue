<script setup lang="ts">
/**
 * Compare affected records for one check across participating projects.
 * @pageId federation.practice
 * @audience maintainer
 * @task compare-results
 * @alternative overview.practices - The index groups checks across the population.
 */
import PublicationTrace from "./PublicationTrace.vue";
import { publicationTrace } from "../model/subjects";
import { go, routeOfUrl } from "../lib/nav";
import { computed, ref } from "vue";
import { plural } from "../lib/words";
import type { Query } from "../lib/routes";
import { states, type Practice } from "../lib/practices";
import { breakdown, count, entityPath, facets, initialGroup, includes, labels, link, paginate, publication } from "../lib/federation-directory";
import { directoryQuery } from "../lib/directory-query";
import { fieldLabel } from "../lib/kind-display";
import DirectoryPager from "./DirectoryPager.vue";
import DirectorySearch from "./DirectorySearch.vue";
import RuleEvidence from "./RuleEvidence.vue";
import ScopeSummary from "./ScopeSummary.vue";
import PracticeBar from "./PracticeBar.vue";

const props = defineProps<{ data: import("../types").CatalogReport; group: Practice; query: Query; title: string }>();
const { text, page, change } = directoryQuery(() => "overview", () => props.query);
const fields = computed(() => facets(props.group.items));
const dimension = computed(() => props.query.group || initialGroup(props.group.items,fields.value));
const origin = computed(() => props.query.entity && props.group.items.find(r => r.id === props.query.entity));
const rows = computed(() => props.group.items.filter(row =>
  !text.value || includes([row.label, row.publisher, ...Object.values(row.fields), ...row.evidence].join(" "), text.value)));
const buckets = computed(() => dimension.value ? breakdown(rows.value, dimension.value) : []);
const population = computed(() => !props.query.focus ? rows.value :
  rows.value.filter(row => dimension.value && row.fields[dimension.value] === props.query.focus));
const counts = computed(() => count(population.value));
const rate = computed(() => {
  const n = population.value.length;
  if (!n || !counts.value.pass && !counts.value.fail) return null;
  if (counts.value.pass === n) return 100;
  return Math.min(99.9,Math.round(1000 * counts.value.pass / n) / 10);
});
const resultsHeading = ref<HTMLElement>();
const selection = computed(() => states.find(s => s === props.query.outcome));
const matches = computed(() => population.value.filter(row => !props.query.outcome || props.query.outcome === row.state));
const pager = computed(() => paginate(matches.value, page.value));
function groupBy(event: Event) {
  const group = (event.target as HTMLSelectElement).value;
  const path = routeOfUrl(new URL(change({group, focus:""}), location.href));
  if (path) go(path);
}
const reset = computed(() => change({q:"", focus:"", outcome:"", group:""}));
</script>

<template>
  <div>
    <p class="fd-overline">{{ title }} · {{ plural(group.items.length,"result") }} · {{ plural(group.publishers.size,"source") }}</p>
    <h2>{{ group.title }}</h2>
    <p v-if="origin" class="fd-small">Comparing with <a :href="link(entityPath(origin.id))">{{ origin.label }}</a> · {{ labels[origin.state] }}</p>
    <div v-if="population.length" class="fd-context">
      <strong v-if="rate !== null">{{ query.focus ? query.focus + " · " : "" }}{{ counts.pass }} / {{ population.length }} passed · {{ rate }}%</strong>
      <strong v-else>No verdicts reported for this group</strong>
      <ScopeSummary :total="population.length" :counts="counts" :states="states" :labels="labels"
        :current="selection" :link="k => change({outcome:k})" />
    </div>
    <div v-if="query.focus || selection" class="fd-selection">
      <span>Showing {{ matches.length }} of {{ population.length }} results{{ selection ? " · " + labels[selection] : "" }}</span>
      <button type="button" @click="resultsHeading?.focus()">Jump to results</button>
      <a :href="reset">Reset to all {{ plural(group.items.length,"result") }}</a>
    </div>
    <p v-if="group.description" class="fd-lead">{{ group.description }}</p>
    <p v-if="selection === 'skipped'">The report marks {{ plural(matches.length,"result") }} as skipped in this selection. Missing inputs or exclusions can cause a skip.</p>
    <p v-else-if="selection === 'unknown'">The source supplied no definitive verdict.</p>
    <p v-else-if="group.rule.fix && counts.fail && selection !== 'pass'"><strong>If this fails</strong> · {{ group.rule.fix }}</p>
    <details class="fd-note">
      <summary>Why this check and when it applies</summary>
      <p v-if="group.why">{{ group.why }}</p>
      <p v-if="group.when">Applies when <code>{{ group.when }}</code></p>
      <p>{{ group.rule.basis === 'judged' ? 'Judged' : 'Measured' }} against <code>{{ group.rule.check }}</code></p>
      <p>Unknown means no definitive rule result was reported. Not evaluated means the source skipped the scorecard. Neither counts as a failure.</p>
    </details>
    <div class="fd-tools">
      <DirectorySearch v-model="text" label="Search subjects and evidence" />
      <label v-if="fields.size">Group by
        <select :value="dimension || ''" @change="groupBy">
          <option v-if="!dimension" value="">Choose field</option>
          <option v-for="key in fields.keys()" :key="key" :value="key">{{ fieldLabel(key) }}</option>
        </select>
      </label>
    </div>
    <div v-if="dimension && buckets.length" class="fd-panel">
      <div class="fd-between"><strong>{{ fieldLabel(dimension) }} · {{ plural(rows.length,"result") }}</strong>
        <a v-if="query.focus" :href="change({focus:'',outcome:''})">All groups</a></div>
      <p class="fd-small"><strong>All groups · pass share before outcome filtering</strong> · Each share includes skipped checks in its denominator. Choose a group to inspect it.</p>
      <a v-for="bucket in buckets" :key="bucket.name" class="fd-row"
         :href="bucket.name ? change({ group: dimension, focus:bucket.name, outcome:'' }) : undefined"
         :aria-current="bucket.name && bucket.name === query.focus ? 'true' : undefined">
        <strong>{{ bucket.name || 'No value' }}</strong>
        <span v-if="!bucket.counts.pass && !bucket.counts.fail" class="fd-ratio">No verdicts · {{ bucket.n }} listed</span>
        <span v-else class="fd-ratio">{{ bucket.counts.pass }} / {{ bucket.n }} passed · {{ Math.round(1000*bucket.counts.pass/bucket.n)/10 }}%</span>
        <PracticeBar :counts="bucket.counts" />
      </a>
    </div>
    <h3 ref="resultsHeading" tabindex="-1">{{ query.focus || "All groups" }} · {{ plural(population.length,"result") }}</h3>
    <nav class="fd-choices" aria-label="Filter by outcome">
      <a :href="change({outcome:''})" :aria-current="!query.outcome ? 'true' : undefined">All {{ population.length }}</a>
      <a v-for="s in states" :key="s" :href="change({outcome:s})" :aria-current="query.outcome === s ? 'true' : undefined">
        <i :data-state="s" />{{ labels[s] }} {{ counts[s] }}</a>
    </nav>

    <div class="fd-between"><p role="status">{{ matches.length }} of {{ population.length }} {{ query.focus ? query.focus + ' ' : '' }}{{ population.length === 1 ? 'result' : 'results' }}{{ selection ? ' · ' + labels[selection] : '' }}</p>
      <a v-if="text || query.outcome || query.focus" :href="reset">Reset filters</a></div>
    <p v-if="selection === 'skipped'" class="fd-small">Not evaluated counts explicit skips, including checks with missing inputs. Unknown counts the remaining results with no verdict. Neither counts as a failure.</p>
    <DirectoryPager aria-label="Results pages above the list" :pager="pager" :change="change" />
    <article v-for="r in pager.rows" :key="JSON.stringify([r.card,r.id])" class="fd-result">
      <div class="fd-between"><a :href="link(entityPath(r.id))"><strong>{{ r.label }}</strong></a>
        <span><i :data-state="r.state" />{{ labels[r.state] }}</span></div>
      <div class="fd-links"><a :href="publication(r.source)">Publication · {{ r.publisher }}</a>
        <a :href="link('rule/'+encodeURIComponent(r.card)+'/'+encodeURIComponent(group.key))">Rule and result</a></div>
      <PublicationTrace :trace="publicationTrace(data,r.source)" compact />
      <details><summary>What supports this result?</summary>
        <RuleEvidence :group="group" :item="r" />
      </details>
    </article>
    <DirectoryPager :pager="pager" :change="change" />
  </div>
</template>
