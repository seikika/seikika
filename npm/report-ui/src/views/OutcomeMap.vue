<script setup lang="ts">
/**
 * Find the affected records for a check and share evidence for one result.
 * @pageId overview.outcomes
 * @audience maintainer
 * @task explain-finding
 * @alternative scorecard - A scorecard compares attainment across several rules.
 */
import { computed, inject, ref, watch } from "vue";
import { matchEdition, useIdentity } from "../lib/snapshot-identity";
import PublicationTrace from "./PublicationTrace.vue";
import { publicationTrace } from "../model/subjects";
import EditionLabel from "./EditionLabel.vue";
import { shareView } from "../lib/share-view";
import { relationshipPeerName } from "../lib/entity-relations";
import { matches } from "../lib/list-filter";
import DirectorySearch from "./DirectorySearch.vue";
import ScopeSummary from "./ScopeSummary.vue";
import { buckets, byRule, labels, mapHref, mapRoute, rulePopulation, type Brief } from "../lib/briefing";
import { enc } from "../lib/href";
import { hrefTo, replaceRoute } from "../lib/nav";
import { title } from "../lib/rings";
import type { Query } from "../lib/routes";
import { ruleTitle } from "../lib/rules";
import { fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";
import RichText from "../components/RichText.vue";

const props = defineProps<{ data: CatalogReport; brief: Brief; query: Query }>();
const size = 10;
const share = inject(shareView);
const digest = useIdentity();
const edition = computed(() => matchEdition(props.query.edition,digest.value));
const blocked = computed(() => edition.value !== "match" && edition.value !== "unbound");
const search = ref(props.query.q ?? "");
watch(() => props.query, q => { search.value = q.q ?? ""; });
const context = computed(() => ({scope:props.query.scope, role:props.query.role, q:search.value}));
function find(value: string) {
  search.value = value;
  replaceRoute(mapRoute(context.value,undefined,order.value));
}
const order = computed(() => props.brief.columns.find(k => k === props.query.outcome) ?? props.brief.first);
const ranked = computed(() => props.brief.rows.filter(({name}) =>
  !search.value || matches(search.value, name, title(props.data,name),
    ...Object.keys(props.data.scorecards[name].rules ?? {}).map(rule => rule + " " + ruleTitle(name,rule))))
  .sort((a, b) => b.counts[order.value] - a.counts[order.value]));
const selection = computed(() => {
  const { card, outcome, rule, page, entity } = props.query;
  const row = props.brief.rows.find(r => r.name === card);
  const key = props.brief.columns.find(k => k === outcome);
  if (!key || !row?.counts[key]) return;
  const groups = byRule(props.data, row.name, key);
  const group = rule ? groups.find(([name]) => name === rule) : groups[0];
  if (!group) return;
  const [name, ids] = group;
  if (entity !== undefined && (!rule || !ids.includes(entity))) return;
  const population = rulePopulation(props.data, row.name, name);
  const pages = Math.ceil(ids.length / size);
  const at = entity ? Math.floor(ids.indexOf(entity) / size) + 1 : Math.min(pages, Math.max(1, Math.trunc(Number(page)) || 1));
  const start = (at - 1) * size;
  const def = props.data.scorecards[row.name].rules?.[name];
  const link = (k: typeof key) => mapHref(context.value,row.name,k,name);
  const source = props.data.itemSources?.[row.name];
  const trace = source && publicationTrace(props.data,source);
  return { trace, row, key, groups, name, def, at, pages, start, ids, population, link, entity, visible: entity ? [entity] : ids.slice(start, start + size) };
});
function evidence(card: string, id: string, rule: string) {
  const value = props.data.scores[card][id].evidence?.[rule];
  if (!value) return [];
  const lines = Array.isArray(value) ? value : [value];
  return lines.filter(line => line !== id && line !== relationshipPeerName(props.data, id));
}
function shareFinding(id: string) {
  const cell = selection.value;
  if (!cell) return;
  const {row,key,name} = cell;
  share?.({
    route: mapRoute(context.value,row.name,key,name,1,id),
    label: [title(props.data,row.name),ruleTitle(row.name,name),labels[key],id].join(" · "),
  });
}
</script>

<template>
  <section class="outcomes">
    <div class="crumbs">
      <a :href="hrefTo('overview')">← Overview</a>
      <a v-if="query.role === 'meta'" :href="hrefTo('meta')">Meta-standard health</a>
      <a v-if="query.card" :href="mapHref(context)">All scorecards</a>
      <span>{{ data.portal }} <template v-if="data.snapshot != null">· #{{ data.snapshot }}</template></span>
    </div>
    <EditionLabel />
    <p v-if="data.editionNote">{{ data.editionNote }}</p>
    <p v-if="query.scope">{{ data.sources?.[query.scope]?.title ?? query.scope }}</p>
    <div v-if="blocked" role="status">
      <h2 v-if="edition === 'pending'">Checking report data…</h2>
      <template v-else>
        <h2>{{ edition === 'different' ? "Different report data" : "Cannot compare report data" }}</h2>
        <div v-if="edition === 'different'">
          <p>Link needs <code>{{ query.edition?.slice(0,12) }}</code> · Open file <code>{{ digest?.slice(0,12) }}</code></p>
          <details><summary>Compare full IDs</summary><p>Link · {{ query.edition }}</p><p>File · {{ digest }}</p></details>
        </div>
        <p>The shared finding is hidden. Ask the sender for the original report file or open the current check map separately.</p>
        <a :href="mapHref(context)">Check map for this report →</a>
      </template>
    </div>
    <template v-else>
    <p v-if="!brief.sum.total">No check results in this scope.</p>
    <p v-else-if="query.card && !selection" role="status">That selection is unavailable in this snapshot. Choose a count below.</p>
    <div v-if="selection" class="branch" :data-bucket="selection.key">
      <p v-if="selection.entity && edition === 'match'" role="status"><strong>Matching report data.</strong> The full data ID matches the shared link.</p>
      <p v-else-if="selection.entity" role="status">This view follows the current report. <template v-if="digest && share">Use Share finding to link this exact data.</template></p>
      <h2>{{ title(data, selection.row.name) }}</h2>
      <p><b>{{ fmt(selection.row.counts[selection.key]) }} of {{ plural(selection.row.counts.total, "check") }} {{ labels[selection.key].toLowerCase() }}</b>
        across {{ plural(Object.keys(data.scorecards[selection.row.name].rules ?? {}).length, "rule") }} on this scorecard.</p>
      <PublicationTrace v-if="selection.trace && selection.trace.hops.length" :trace="selection.trace" />
      <p v-if="!selection.entity && selection.groups.length > 1">Choose a rule. Each count covers the entities with this outcome.</p>
      <div v-if="!selection.entity && selection.groups.length > 1" class="choices rules">
        <a v-for="[rule, ids] in selection.groups" :key="rule"
          :href="mapHref(context, selection.row.name, selection.key, rule)"
          :aria-current="rule === selection.name ? 'true' : undefined">
          {{ ruleTitle(selection.row.name, rule) }} <b>{{ fmt(ids.length) }}</b>
        </a>
      </div>
      <div class="tree">
        <h3>{{ labels[selection.key] }} · Rule “{{ ruleTitle(selection.row.name, selection.name) }}”</h3>
        <p>{{ fmt(selection.ids.length) }} of {{ plural(selection.population.result.total, "entity", "entities") }} {{ labels[selection.key].toLowerCase() }} for this rule.
          <span v-if="selection.population.excluded">{{ fmt(selection.population.excluded) }} outside this count (skipped or no result).</span>
        </p>
        <p v-if="selection.key === 'pass' || selection.key === 'fail'">Check the current revision and rerun this rule before acting on a saved result.</p>
        <ul :class="{selected:selection.entity}">
          <li v-for="id in selection.visible" :key="id">
            <div class="item">
              <a :href="hrefTo('entity/' + enc(id))">{{ relationshipPeerName(data,id) }}</a>
              <button v-if="share" :disabled="digest === undefined" class="sk-button" data-size="sm" type="button" @click="shareFinding(id)">Share finding</button>
            </div>
            <details v-if="id !== relationshipPeerName(data,id)"><summary>Entity ID</summary><code>{{ id }}</code></details>
            <div v-for="(line,i) in evidence(selection.row.name,id,selection.name)" :key="i">{{ line }}</div>
          </li>
        </ul>
        <ScopeSummary :total="selection.population.result.total" :states="buckets" :counts="selection.population.result"
          :labels="labels" :current="selection.key" :link="selection.link" />
        <p v-if="data.scorecards[selection.row.name].description"><RichText :text="data.scorecards[selection.row.name].description!" /></p>
        <p v-if="selection.key === 'fail' && selection.def?.fix"><b>How to fix it</b> · <RichText :text="selection.def.fix" /></p>
        <p v-else-if="selection.key === 'unknown'">Run the missing check before relying on this result.</p>
        <p v-else-if="selection.key === 'vacuous'">This rule needs a review. Its name describes the requirement. No assessment has established that it holds.</p>
        <p v-else-if="selection.key === 'waived'">Review the exception before treating the requirement as satisfied.</p>
        <div class="crumbs">
          <a v-if="selection.def" :href="hrefTo('rule/' + enc(selection.row.name) + '/' + enc(selection.name))">Rule and rationale →</a>
          <a :href="hrefTo('scorecard/' + enc(selection.row.name))">Full scorecard →</a>
        </div>
        <a v-if="selection.entity" :href="mapHref(context,selection.row.name,selection.key,selection.name,selection.at)">
          ← Back to all {{ plural(selection.ids.length, "entity", "entities") }} · {{ labels[selection.key] }}
        </a>

        <div v-if="!selection.entity && selection.pages > 1" class="crumbs">
          <a v-if="selection.at > 1" :href="mapHref(context, selection.row.name, selection.key, selection.name, selection.at - 1)">← Previous</a>
          {{ selection.start + 1 }}–{{ selection.start + selection.visible.length }} of {{ fmt(selection.ids.length) }}
          <a v-if="selection.at < selection.pages" :href="mapHref(context, selection.row.name, selection.key, selection.name, selection.at + 1)">Next →</a>
        </div>
      </div>
    </div>
    <template v-if="!selection && brief.sum.total">
      <h2>{{ query.role === 'meta' ? 'Meta-standard check map' : 'Check map' }}</h2>
      <p>{{ plural(brief.rows.length, "scorecard") }} · {{ plural(brief.sum.total, "check") }}. Stronger colour means a larger share of that row. Sort by outcome below. Choose a cell to see rules and evidence.</p>
      <div class="choices sorting">
        <a v-for="k in brief.columns" :key="k" :data-bucket="k" :href="mapHref(context, undefined, k)"
          :aria-current="order === k ? 'true' : undefined">{{ labels[k] }} · {{ fmt(brief.sum[k]) }}{{ order === k ? ' ↓' : '' }}</a>
      </div>
      <DirectorySearch :model-value="search" label="Find a scorecard or rule" @update:model-value="find" />
      <p v-if="search" role="status">Showing {{ ranked.length }} of {{ brief.rows.length }} scorecards. Outcome totals cover all scorecards.</p>
      <table v-if="ranked.length">
        <thead><tr><th scope="col">Scorecard</th><th v-for="k in brief.columns" :key="k" scope="col">{{ labels[k] }}</th></tr></thead>
        <tbody>
          <tr v-for="row in ranked" :key="row.name">
            <th scope="row"><a :href="hrefTo('scorecard/' + enc(row.name))">{{ title(data, row.name) }}</a></th>
            <td v-for="k in brief.columns" :key="k" :data-bucket="k">
              <a v-if="row.counts[k]" :href="mapHref(context, row.name, k)"
                :style="{ '--weight': 8 + 22 * row.counts[k] / row.counts.total + '%' }">
                <span class="sr">{{ title(data, row.name) }} · </span><span class="axis">{{ labels[k] + " " }}</span>{{ fmt(row.counts[k]) }}</a>
              <span v-else><span>{{ labels[k] }}</span>0</span>
            </td>
          </tr>
        </tbody>
      </table>
    </template>
    </template>
  </section>
</template>

<style scoped>
summary { cursor:pointer; min-height:32px; }
.outcomes { overflow-wrap:anywhere; font-size:14px; font-variant-numeric:tabular-nums; }
.crumbs,.choices { display:flex; align-items:center; gap:6px 14px; flex-wrap:wrap; margin-bottom:12px; }
.crumbs a,li a,th a { display:inline-block; min-height:26px; }
.crumbs span { margin-inline-start:auto; color:var(--muted); }
.choices a { padding:7px 10px; border-radius:6px; border:1px solid var(--line); }
.choices a b { margin-left:6px; }
.choices [aria-current] { box-shadow:inset 0 0 0 2px var(--hue); color:var(--fg); font-weight:700; }
.tree { border-inline-start:3px solid var(--hue); margin:16px 0 28px; padding-left:18px; }
.tree h3 { font-size:16px; color:var(--fg); text-transform:none; letter-spacing:normal; }
.tree ul { list-style:none; padding:0; }
.tree li { position:relative; padding:8px 0; border-top:1px solid var(--line); }
.tree li::before { content:""; position:absolute; top:18px; left:-18px; width:12px; border-top:2px solid var(--hue); }
.tree .item { display:flex; gap:4px 16px; align-items:start; justify-content:space-between; }
.tree .item a { min-width:24px; }
.tree .item button { flex-shrink:0; }
@media (max-width:600px) { .tree .item { flex-direction:column; } }
.tree li div { color:var(--muted); }
.outcomes table { border-collapse:separate; border-spacing:4px; width:100%; table-layout:fixed; }
.outcomes th,.outcomes td { border:0; text-align:center; padding:0; }
.outcomes th:first-child { text-align:start; width:35%; }
.outcomes td a,.outcomes td > span { display:block; border-radius:5px; padding:9px 3px; }
.outcomes td a { background:color-mix(in srgb,var(--hue) var(--weight),var(--card)); color:var(--fg); font-weight:650; }
.outcomes td a:hover { outline:2px solid var(--hue); }
.outcomes td span span { display:none; }
@media (min-width:761px) {
  .outcomes .axis { position:absolute; width:1px; height:1px; overflow:hidden; clip:rect(0 0 0 0); white-space:nowrap; }
}
@media (max-width:760px) {
  .outcomes table,.outcomes tbody { display:block; }
  .outcomes thead { display:none; }
  .outcomes tr { display:grid; grid-template-columns:repeat(auto-fit,minmax(78px,1fr)); gap:4px; margin:14px 0; }
  .outcomes th:first-child { width:100%; grid-column:1/-1; }
  .outcomes td span span,.outcomes td .axis { display:block; font-size:12px; }
}
</style>
