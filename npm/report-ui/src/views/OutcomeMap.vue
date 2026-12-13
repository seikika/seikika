<script setup lang="ts">
import { computed } from "vue";
import { byRule, labels, mapHref, type Brief } from "../lib/briefing";
import { enc } from "../lib/href";
import { hrefTo } from "../lib/nav";
import { title } from "../lib/rings";
import type { Query } from "../lib/routes";
import { ruleTitle } from "../lib/rules";
import { fmt, plural } from "../lib/words";
import type { ReportData } from "../types";
import RichText from "../components/RichText.vue";

const props = defineProps<{ data: ReportData; brief: Brief; query: Query }>();
const size = 10;
const order = computed(() => props.brief.columns.find(k => k === props.query.outcome) ?? props.brief.first);
const ranked = computed(() => props.brief.rows.slice().sort((a, b) => b.counts[order.value] - a.counts[order.value]));
const selection = computed(() => {
  const { card, outcome, rule, page } = props.query;
  const row = props.brief.rows.find(r => r.name === card);
  const key = props.brief.columns.find(k => k === outcome);
  if (!key || !row?.counts[key]) return;
  const groups = byRule(props.data, row.name, key);
  const group = rule ? groups.find(([name]) => name === rule) : groups[0];
  if (!group) return;
  const [name, ids] = group;
  const pages = Math.ceil(ids.length / size);
  const at = Math.min(pages, Math.max(1, Math.trunc(Number(page)) || 1));
  const start = (at - 1) * size;
  const def = props.data.scorecards[row.name].rules?.[name];
  return { row, key, groups, name, def, at, pages, start, ids, visible: ids.slice(start, start + size) };
});
function evidence(card: string, id: string, rule: string) {
  const value = props.data.scores[card][id].evidence?.[rule];
  return Array.isArray(value) ? value.join(" · ") : value;
}
</script>

<template>
  <section class="outcomes">
    <div class="crumbs">
      <a :href="hrefTo('overview')">← Overview</a>
      <a v-if="query.card" :href="mapHref(query.scope)">All scorecards</a>
      <span>{{ data.portal }} <template v-if="data.snapshot != null">· #{{ data.snapshot }}</template></span>
    </div>
    <p v-if="query.scope">{{ data.sources?.[query.scope]?.title ?? query.scope }}</p>
    <p v-if="!brief.sum.total">No check results in this scope.</p>
    <p v-else-if="query.card && !selection" role="status">That selection is unavailable in this snapshot. Choose a count below.</p>
    <div v-if="selection" class="branch" :data-bucket="selection.key">
      <h2>{{ title(data, selection.row.name) }} · {{ fmt(selection.row.counts[selection.key]) }} {{ labels[selection.key].toLowerCase() }}</h2>
      <p>Choose a rule to see the affected items. The largest group opens first.</p>
      <div class="choices rules">
        <a v-for="[rule, ids] in selection.groups" :key="rule"
          :href="mapHref(query.scope, selection.row.name, selection.key, rule)"
          :aria-current="rule === selection.name ? 'true' : undefined">
          {{ ruleTitle(selection.row.name, rule) }} <b>{{ fmt(ids.length) }}</b>
        </a>
      </div>
      <div class="tree">
        <h3>{{ ruleTitle(selection.row.name, selection.name) }} · {{ plural(selection.ids.length, "item") }}</h3>
        <p v-if="selection.key === 'fail' && selection.def?.fix"><b>How to fix it</b> · <RichText :text="selection.def.fix" /></p>
        <p v-else-if="selection.key === 'unknown'">Run the missing check before relying on this result.</p>
        <p v-else-if="selection.key === 'vacuous'">Request an assessment before relying on this result.</p>
        <p v-else-if="selection.key === 'waived'">Review the exception before treating the requirement as satisfied.</p>
        <div class="crumbs">
          <a v-if="selection.def" :href="hrefTo('rule/' + enc(selection.row.name) + '/' + enc(selection.name))">Rule and rationale →</a>
          <a :href="hrefTo('scorecard/' + enc(selection.row.name))">Full scorecard →</a>
        </div>
        <ul>
          <li v-for="id in selection.visible" :key="id">
            <a :href="hrefTo('entity/' + enc(id))">{{ id }}</a>
            <div v-if="evidence(selection.row.name, id, selection.name)">{{ evidence(selection.row.name, id, selection.name) }}</div>
          </li>
        </ul>
        <div v-if="selection.pages > 1" class="crumbs">
          <a v-if="selection.at > 1" :href="mapHref(query.scope, selection.row.name, selection.key, selection.name, selection.at - 1)">← Previous</a>
          {{ selection.start + 1 }}–{{ selection.start + selection.visible.length }} of {{ fmt(selection.ids.length) }}
          <a v-if="selection.at < selection.pages" :href="mapHref(query.scope, selection.row.name, selection.key, selection.name, selection.at + 1)">Next →</a>
        </div>
      </div>
    </div>
    <h2>Check map</h2>
    <template v-if="brief.sum.total">
      <p>{{ plural(brief.rows.length, "scorecard") }} · {{ plural(brief.sum.total, "check") }}. Stronger colour means a larger share of that row. Sort by outcome below. Choose a cell to see rules and evidence.</p>
      <div class="choices sorting">
        <a v-for="k in brief.columns" :key="k" :data-bucket="k" :href="mapHref(query.scope, undefined, k)"
          :aria-current="order === k ? 'true' : undefined">{{ labels[k] }} · {{ fmt(brief.sum[k]) }}{{ order === k ? ' ↓' : '' }}</a>
      </div>
      <table>
        <thead><tr><th scope="col">Scorecard</th><th v-for="k in brief.columns" :key="k" scope="col">{{ labels[k] }}</th></tr></thead>
        <tbody>
          <tr v-for="row in ranked" :key="row.name">
            <th scope="row"><a :href="hrefTo('scorecard/' + enc(row.name))">{{ title(data, row.name) }}</a></th>
            <td v-for="k in brief.columns" :key="k" :data-bucket="k">
              <a v-if="row.counts[k]" :href="mapHref(query.scope, row.name, k)"
                :aria-current="row.name === selection?.row.name && k === selection.key ? 'true' : undefined"
                :style="{ '--weight': 8 + 22 * row.counts[k] / row.counts.total + '%' }">
                <span class="sr">{{ title(data, row.name) }} · </span><span class="axis">{{ labels[k] + " " }}</span>{{ fmt(row.counts[k]) }}</a>
              <span v-else><span>{{ labels[k] }}</span>0</span>
            </td>
          </tr>
        </tbody>
      </table>
    </template>
  </section>
</template>

<style scoped>
.outcomes { overflow-wrap:anywhere; font-size:14px; font-variant-numeric:tabular-nums; }
.crumbs,.choices { display:flex; align-items:center; gap:6px 14px; flex-wrap:wrap; margin-bottom:12px; }
.crumbs a,li a,th a { display:inline-block; min-height:26px; }
.crumbs span { margin-inline-start:auto; color:var(--muted); }
.choices a { padding:7px 10px; border-radius:6px; border:1px solid var(--line); }
.choices a b { margin-left:6px; }
.outcomes [aria-current] { box-shadow:inset 0 0 0 2px var(--hue); color:var(--fg); font-weight:700; }
.tree { border-inline-start:3px solid var(--hue); margin:16px 0 28px; padding-left:18px; }
.tree h3 { font-size:16px; color:var(--fg); text-transform:none; letter-spacing:normal; }
.tree ul { list-style:none; padding:0; }
.tree li { position:relative; padding:8px 0; border-top:1px solid var(--line); }
.tree li::before { content:""; position:absolute; top:18px; left:-18px; width:12px; border-top:2px solid var(--hue); }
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
  .outcomes tr { display:flex; flex-wrap:wrap; gap:4px; margin:14px 0; }
  .outcomes th:first-child { width:100%; }
  .outcomes td { flex:1 1 68px; }
  .outcomes td span span,.outcomes td .axis { display:block; font-size:12px; }
}
</style>
