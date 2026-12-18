<script setup lang="ts">
/**
 * Trace failed records to evidence and see how to fix them.
 * @pageId rule
 * @audience maintainer
 * @task interpret-rule
 * @alternative rule.quality - The author review assesses the rule itself.
 */
/** One rule of one scorecard: why it exists, how it is decided, its outcomes and who is not passing. */
import { hrefTo } from "../lib/nav";
import { computed, ref } from "vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import BasisBadge from "../components/BasisBadge.vue";
import LevelBadge from "../components/LevelBadge.vue";
import RefLinks from "../components/RefLinks.vue";
import RichText from "../components/RichText.vue";
import RuleProvenance from "../components/RuleProvenance.vue";
import { BASIS, basisOf } from "../lib/basis";
import { enc } from "../lib/href";
import { fill, UNRUN } from "../lib/levels";
import { useGrown } from "../lib/motion";
import { shortId, title } from "../lib/rings";
import type { Route } from "../lib/routes";
import { ruleTitle } from "../lib/rules";
import { isPassing } from "../lib/status";
import type { Summary } from "../lib/summary";
import { fmt, plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary; route: Route }>();
const card = computed(() => props.route.scorecard as string);
const name = computed(() => props.route.rule as string);
const sc = computed(() => props.data.scorecards[card.value]);
const def = computed(() => sc.value.rules[name.value]);
const basis = computed(() => basisOf(def.value) as "measured" | "judged");
const role = computed(() => scorecardRole(sc.value));
const heading = computed(() => ruleTitle(card.value, name.value));
const cardTitle = computed(() => title(props.data, card.value));
const cardHref = computed(() => hrefTo("scorecard/" + enc(card.value)));
const scores = computed(() => (props.data.scores || {})[card.value] || {});

const outcomes = computed(() => {
  const tally = { pass: 0, waived: 0, fail: 0, unknown: 0 };
  const failing: string[] = [];
  const rows = scores.value;
  for (const id of Object.keys(rows)) {
    const o = (rows[id].rules || {})[name.value];
    if (!o || o === "skipped" || rows[id].level === "skipped") continue;
    tally[o] = (tally[o] || 0) + 1;
    if (!isPassing(o)) failing.push(id);
  }
  // A rule that measures how far off each entity is (lines over a limit, findings) lists the furthest first.
  const measureOf = (id: string) => {
    const m = (rows[id].measures || {})[name.value];
    return typeof m === "number" ? m : null;
  };
  const failFirst = (id: string) => rows[id].rules[name.value] === "fail" ? 0 : 1;
  failing.sort((a, c) => failFirst(a) - failFirst(c) || (measureOf(c) || 0) - (measureOf(a) || 0) || a.localeCompare(c));
  const measured = failing.some(id => measureOf(id) != null);
  const allFail = failing.every(id => rows[id].rules[name.value] === "fail");
  const onlyUnrun = tally.unknown > 0 && failing.length === tally.unknown;
  const all = tally.pass + tally.waived + tally.fail + tally.unknown;
  const level = def.value.level;
  // Worst on the left, as on every level bar.
  const parts = [
    { k: "fail", n: tally.fail, c: "var(--fail)", t: "fail" },
    { k: "unknown", n: tally.unknown, c: UNRUN, t: "not run in this build" },
    { k: "waived", n: tally.waived, c: "var(--muted)", t: "waived" },
    { k: "pass", n: tally.pass, c: level ? fill(level) : "var(--pass)", t: level ? "pass, toward " + level : "pass" },
  ].filter(p => p.n);
  return { failing, measured, allFail, onlyUnrun, all, parts, waived:tally.waived };
});
const grown = useGrown();
const limit = ref(10);
const shown = computed(() => outcomes.value.failing.slice(0, limit.value).map(id => {
  const row = scores.value[id];
  const ev = (row.evidence || {})[name.value];
  const items = ev == null ? [] : Array.isArray(ev) ? ev : [ev];
  return {
    id,
    outcome: row.rules[name.value] as string,
    label: id.indexOf(":") > 0 ? id.slice(id.indexOf(":") + 1) : shortId(id),
    details: items.slice(0,3).map(item => typeof item === "string" ? item : JSON.stringify(item)),
    more: items.length - 3,
  };
}));
const ruleLinks = computed(() => def.value.links || []);
const cardLinks = computed(() => sc.value.links || []);
</script>

<template>
  <div>
    <section data-focus="">
      <nav class="crumb" aria-label="Breadcrumb"><a :href="hrefTo('scorecards')">Scorecards</a>{{ " / " }}<a :href="cardHref">{{ cardTitle }}</a>{{ " / " + heading }}</nav>
      <div class="ehead">
        <div>
          <h2 tabindex="-1">{{ heading }}</h2>
          <div class="sub"><RoleMark v-if="role" :role="role" />{{ " " }}<code class="rid">{{ name }}</code>{{ " · a rule of " }}<a :href="cardHref">{{ cardTitle }}</a><span v-if="def.level">{{ " · needed for " }}<LevelBadge :level="def.level" /></span></div>
          <p v-if="role === 'meta'">A failure here is about the standard's form. The work that standard rates can still fail.</p>
          <p v-else-if="role === 'standard'">A failure here is about the work this standard rates.</p>
        </div>
        <BasisBadge :basis="basis" />
      </div>
      <h3>Outcomes on the items this rule checks</h3>
      <template v-if="outcomes.all">
        <div class="bar lg" role="img" :aria-label="outcomes.parts.map(p => p.n + ' ' + p.t).join(', ')"><span v-for="p in outcomes.parts" :key="p.k"
          :style="{ flexGrow: grown ? p.n : 0, flexBasis: 0, background: p.c }" :title="p.n + ' ' + p.t"></span></div>
        <div class="legend"><span v-for="p in outcomes.parts" :key="p.k"><span class="dot" :style="{ background: p.c }"></span><b>{{ fmt(p.n) }}</b>{{ " " + p.t }}</span></div>
      </template>
      <p v-else class="empty">No entity is in scope.</p>
    </section>
    <section v-if="outcomes.failing.length">
      <div class="head">
        <h2>{{ outcomes.onlyUnrun ? 'Checks that did not run' : 'Not passing' }}</h2>
        <span class="sub">{{ plural(outcomes.failing.length, "entity", "entities") + (outcomes.measured ? ", furthest off first" : outcomes.allFail || outcomes.onlyUnrun ? "" : ", failures first") }}</span>
      </div>
      <div>
        <div v-for="row in shown" :key="row.id" class="rule-outcome-row">
          <a :href="hrefTo('entity/' + enc(row.id))" class="erow">
            <div class="name">{{ row.label }}<span class="chev" aria-hidden="true">›</span><small v-for="(detail,i) in row.details" :key="i">{{ detail }}</small><small v-if="row.more > 0">{{ row.more }} more in the record</small></div>
          </a>
          <div class="rule-outcome-meta">
            <span :class="'outcome ' + row.outcome">{{ row.outcome === "unknown" ? "not run in this build" : row.outcome }}</span>
            <RuleProvenance :data="data" :card="card" :rule="name" :score="scores[row.id]" :subject="row.label" />
          </div>
        </div>
        <div v-if="outcomes.failing.length > limit" class="more"><button type="button" class="link" @click="limit = Infinity">Show all {{ outcomes.failing.length }}</button></div>
      </div>
    </section>
    <section v-else-if="outcomes.waived"><p>Every record in scope passed or had a waiver.</p></section>
    <section v-else-if="outcomes.all"><p class="empty good">✓ Every entity in scope passes this rule.</p></section>
    <section>
      <template v-if="def.fix && !outcomes.onlyUnrun">
        <h3>How to fix a failure</h3>
        <p style="margin:0"><RichText :text="def.fix" /></p>
      </template>
      <div v-if="def.rationale || ruleLinks.length" class="rationale">
        <b>Why it exists</b>
        <div v-if="def.rationale"><RichText :text="def.rationale" /></div>
        <RefLinks :links="ruleLinks" />
        <template v-if="!ruleLinks.length">
          <div v-if="cardLinks.length" class="sub" style="margin-top:6px">{{ "Read more, from the " }}<a :href="cardHref">{{ cardTitle }}</a>{{ " scorecard:" }}</div>
          <RefLinks :links="cardLinks" />
        </template>
      </div>
      <p v-else class="sub">This rule has no rationale yet.</p>
      <h3>How it is decided</h3>
      <p style="margin:0"><BasisBadge :basis="basis" />{{ " " + BASIS[basis].desc }}</p>
      <div class="cel">{{ def.check }}</div>
    </section>
  </div>
</template>

<style scoped>
.rule-outcome-row { display:grid; grid-template-columns:minmax(0,1fr) auto; align-items:center; gap:4px; border-top:1px solid var(--color-line); }
.rule-outcome-row .erow { display:block; border-top:0; }
.rule-outcome-row a.erow .name small { white-space:normal; overflow-wrap:anywhere; overflow:visible; }
.rule-outcome-meta { display:flex; align-items:center; gap:6px; padding-inline:8px; }
@media (max-width:600px) {
  .rule-outcome-row { grid-template-columns:minmax(0,1fr); gap:0; }
  .rule-outcome-row .erow { padding-block-end:0; }
  .rule-outcome-meta { flex-wrap:wrap; }
}
</style>
