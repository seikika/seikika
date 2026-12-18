<script setup lang="ts">
/**
 * Find weak rules and scorecards and inspect a failed check on a definition.
 * @pageId overview.standards
 * @audience author
 * @task evaluate-standards
 * @alternative meta - Meta health summarizes the system rather than a selected definition.
 */
import { computed } from "vue";
import { title } from "../lib/rings";
import { ruleTitle } from "../lib/rules";
import { mapHref } from "../lib/briefing";
import { qualityPage, qualityIndex, standardReviews } from "../model/quality";
import { guideHref, scopedHref } from "../lib/guide";
import type { Query } from "../lib/routes";
import type { CatalogReport } from "../types";
import { fmt, plural } from "../lib/words";
import GuideFilter from "./GuideFilter.vue";
import StandardReview from "./StandardReview.vue";

const props = defineProps<{ data: CatalogReport; query: Query }>();
const index = computed(() => qualityIndex(standardReviews(props.data)));
const result = computed(() => qualityPage(index.value,props.query));
const labels = { "":"All", fail:"Failed checks", missing:"Not run or pending", unrated:"Unrated" };
const filters = computed(() => result.value.filters.map(row => ({ ...row, label:labels[row.key] })));
function link(changes: Query = {}) {
  const {q,outcome,page} = props.query;
  return guideHref("standards",props.query,{q,outcome,page,...changes});
}
</script>

<template>
  <section class="quality" aria-labelledby="quality-title">
    <h2 id="quality-title">How good are the standards?</h2>
    <p v-if="!query.q && !query.entity">These checks rate how rules and scorecards are written, tested and reviewed. A well-tested rule can still measure the wrong thing. Its results on the work are counted separately.</p>
    <template v-if="query.entity">
      <a :href="link()">← {{ query.q || query.outcome ? 'Matching definitions' : 'All definitions' }}</a>
      <StandardReview v-if="result.item" :item="result.item" :query="query" :data="data" />
      <p v-else role="status">That definition is unavailable in this scope.</p>
    </template>
    <template v-else>
      <p v-if="!result.rated" class="note">No quality results for these definitions. Publish a meta-standard that evaluates rules or scorecards to see coverage. Start by testing a rule against examples that should pass and fail.</p>
      <p v-else-if="!query.q"><b>{{ plural(filters[1].total,"definition") }} with failures</b> out of {{ fmt(filters[0].total) }} in the inventory.
        <a :href="scopedHref('meta',query.scope)">All meta-standards →</a></p>
      <GuideFilter view="standards" :query="query" label="Find a rule or scorecard" />
      <details :open="!query.q">
        <summary>Filter by quality{{ query.outcome ? ' · '+filters.find(f => f.key === query.outcome)?.label : '' }}</summary>
      <nav aria-label="Quality filters">
        <a v-for="f in filters" :key="f.key" :aria-current="(query.outcome ?? '') === f.key ? 'true' : undefined"
          :href="link({outcome:f.key || undefined,page:undefined})">{{ f.label }} · {{ fmt(f.total) }}</a>
      </nav>
      <p>Counts before search. A definition can have failed checks and pending results. Unrated means no applicable results.</p>
      </details>
      <details v-if="result.patterns.length && !query.q && !query.outcome" class="patterns">
        <summary>Recurring failures · {{ plural(result.patterns.length,"check") }}</summary>
        <p>Each row counts definitions with a result for that check. Rows can overlap. A check may fail because a review is missing or out of date. Open its evidence before judging the work.</p>
        <a v-for="group in result.patterns" :key="JSON.stringify([group.card,group.rule])"
          :href="mapHref({scope:query.scope,role:'meta'},group.card,'fail',group.rule)">
          <span>{{ ruleTitle(group.card,group.rule) }}<small>{{ title(data,group.card) }}</small></span>
          <b>{{ fmt(group.failed) }} of {{ fmt(group.total) }} failed</b>
        </a>
      </details>
      <p role="status">{{ plural(result.matches,"match","matches") }} · Most failed checks first</p>
      <ul>
        <li v-for="row in result.rows" :key="row.id">
          <a :href="link({entity:row.id})"><strong>{{ row.label }}</strong><small>{{ row.id }}</small></a>
          <div v-if="row.totals.total">
            <span>{{ row.totals.pass }} of {{ row.totals.total }} passed</span>
            <b v-if="row.totals.fail">{{ row.totals.fail }} failed</b>
            <span v-if="row.totals.unknown">{{ row.totals.unknown }} not run</span>
            <span v-if="row.totals.vacuous">{{ row.totals.vacuous }} pending</span>
            <span v-if="row.totals.waived">{{ row.totals.waived }} waived</span>
          </div>
          <span v-else>Unrated</span>
        </li>
      </ul>
      <nav v-if="result.pages>1" aria-label="Definition pages">
        <a v-if="result.page>1" :href="link({page:String(result.page-1)})">← Previous</a>
        Page {{ result.page }} of {{ result.pages }}
        <a v-if="result.page<result.pages" :href="link({page:String(result.page+1)})">Next →</a>
      </nav>
    </template>
  </section>
</template>

<style scoped>
.quality { overflow-wrap:anywhere; }
h2 { font-size:clamp(22px,3vw,34px); letter-spacing:-.025em; }
p { max-width:75ch; line-height:1.5; }
.note { background:var(--color-tint); padding:1rem; }
summary { padding-block:10px; cursor:pointer; font-weight:600; }
a { display:inline-block; min-height:32px; }
.patterns { background:var(--color-tint); padding:4px 14px; border-radius:10px; }
.patterns a { display:flex; flex-wrap:wrap; justify-content:space-between; gap:.4rem 1rem; padding:12px 0; border-top:1px solid var(--line); }
.patterns b { font-variant-numeric:tabular-nums; }
nav,li,li div { display:flex; flex-wrap:wrap; align-items:center; gap:.35rem 1rem; }
nav a { padding:8px; border-radius:6px; }
nav [aria-current] { background:var(--color-tint); outline:1px solid; font-weight:600; }
ul { padding:0; margin:0; list-style:none; }
li { padding:12px 0; justify-content:space-between; border-top:1px solid var(--line); }
li a { flex:1 1 18rem; min-width:0; }
small { color:var(--muted); display:block; font-size:14px; }
li b { color:var(--fg); background:var(--color-tint); padding:.3rem .5rem; }
</style>
