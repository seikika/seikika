<script setup lang="ts">
/**
 * An entity's report card: one row per scorecard that rates it, grouped by who checks it (tools,
 * agents, the meta-standards, comparisons). A row shows the level, how the kind spreads across the
 * scorecard's levels, a tick per check and the next step; it opens to the next step and the rules
 * (`NextStep`, `RuleResults`). The first row with something to fix starts open.
 */
import { computed } from "vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import BasisKey from "../components/BasisKey.vue";
import LevelBadge from "../components/LevelBadge.vue";
import LevelPill from "../components/LevelPill.vue";
import StandingChip from "../components/StandingChip.vue";
import { unrunIn, unrunWords } from "../lib/bars";
import { basisOf } from "../lib/basis";
import { nextLevel } from "../lib/campaigns";
import { entityScores, evidenceItems, noReviewYet } from "../lib/entity-scores";
import { enc } from "../lib/href";
import { fill } from "../lib/levels";
import { hrefTo } from "../lib/nav";
import { levelSpread } from "../lib/peers";
import { productName, title } from "../lib/rings";
import { isComparative, ruleTitleOf } from "../lib/rules";
import { blockers, isPassing } from "../lib/status";
import type { Summary } from "../lib/summary";
import { unassessedIn } from "../lib/tracks";
import { kindCount, kindNoun } from "../lib/kinds";
import type { ReportData } from "../types";
import NextStep from "./NextStep.vue";
import RuleResults from "./RuleResults.vue";

const props = defineProps<{ data: ReportData; summary: Summary; id: string }>();
const m = computed(() => entityScores(props.data, props.summary, props.id));
const kindWord = computed(() => (m.value.kind ? kindNoun(props.data, m.value.kind) : "entities"));
const oneWord = computed(() => (m.value.kind ? kindCount(props.data, m.value.kind, 1).replace(/^1 /, "") : "entity"));

type Tick = { rule: string; title: string; state: "ok" | "fail" | "unk" };

/** A check's tick: a pass, a failure, or not known yet (not run, or judged with no assessment). */
function tickOf(outcome: string, absent: boolean): { state: Tick["state"]; words: string } {
  if (outcome === "unknown") return { state: "unk", words: "not run" };
  if (absent) return { state: "unk", words: "not assessed yet" };
  return isPassing(outcome) ? { state: "ok", words: "passes" } : { state: "fail", words: "fails" };
}

/** The next step in a few words: run the unrun checks, fix the one rule, or how many rules stand in the way. */
function nextWords(sc: ReportData["scorecards"][string], unrun: readonly string[], next: string | null, need: readonly string[]): string {
  if (unrun.length) return "run " + unrun.length + (unrun.length === 1 ? " check" : " checks");
  if (!next) return "at the top level";
  if (need.length === 1) return ruleTitleOf(sc, need[0]) + " for " + next;
  return need.length ? need.length + " rules for " + next : "";
}
const rows = computed(() => m.value.cards.filter(n => !isComparative(props.data, n)).map(name => {
  const D = props.data;
  const sc = D.scorecards[name];
  const score = D.scores[name][props.id];
  const order = sc.levels || [];
  const here = { measured: 0, judged: 0 };
  const ticks: Tick[] = Object.keys(score.rules || {})
    .filter(r => score.rules[r] !== "skipped")
    .sort((a, b) => order.indexOf(sc.rules?.[a]?.level ?? "") - order.indexOf(sc.rules?.[b]?.level ?? "") || a.localeCompare(b))
    .map(r => {
      const rule = sc.rules?.[r];
      here[basisOf(rule)]++;
      const o = score.rules[r];
      const absent = noReviewYet(rule, evidenceItems(score, r));
      const tick = tickOf(o, absent);
      return { rule: r, title: ruleTitleOf(sc, r) + ": " + tick.words, state: tick.state };
    });
  const unrun = unrunIn(sc, score);
  const next = nextLevel(sc, score.level);
  const need = next ? blockers(sc, score, next) : [];
  const skipped = score.level === "skipped";
  const nextText = skipped ? "" : nextWords(sc, unrun, next, need);
  return {
    name, sc, score, ticks, here, unrun, skipped, nextText,
    pass: ticks.filter(t => t.state === "ok").length,
    role: scorecardRole(sc),
    unjudged: unassessedIn(D, name, props.id),
    spread: skipped ? null : levelSpread(D.scores[name], order, props.id),
    open: !skipped && ticks.some(t => t.state !== "ok"),
    unrunWords: unrun.length ? unrunWords(sc, unrun) : "",
  };
}));
type Row = (typeof rows.value)[number];
const comparisons = computed(() => m.value.cards.filter(n => isComparative(props.data, n)).map(name => {
  const c = (props.data.comparisons || {})[name];
  const peer = (c.peers || [])[0];
  const v = (c.verdict || {})[peer];
  const who = productName(props.data, c.subject, c.titles);
  return { name, standing: v, chip: who + " " + (v || "unknown"), sub: who + " vs " + productName(props.data, peer, c.titles) };
}));
const rated = computed(() => rows.value.filter(r => !r.skipped));
const groups = computed(() => {
  const standard = rated.value.filter(r => r.role !== "meta");
  const judged = (r: Row) => r.here.judged > 0 && r.here.measured === 0;
  return [
    { key: "tools", title: "Checked by tools", rows: standard.filter(r => !judged(r)) },
    { key: "judged", title: "Judged by agents", rows: standard.filter(judged) },
    { key: "meta", title: "Meta-standards", rows: rated.value.filter(r => r.role === "meta") },
  ].filter(g => g.rows.length);
});
const firstOpen = computed(() => groups.value.flatMap(g => g.rows).find(r => r.open)?.name);
const skipped = computed(() => rows.value.filter(r => r.skipped));
const checks = computed(() => rated.value.reduce((a, r) => ({ pass: a.pass + r.pass, all: a.all + r.ticks.length }), { pass: 0, all: 0 }));

const BAR = 16;
function bars(row: Row) {
  const s = row.spread!;
  const top = Math.max(...s.counts.map(c => c.n), 1);
  return s.counts.map((c, i) => ({ ...c, x: i * BAR + 1, h: Math.max(c.n ? 2 : 0.6, 20 * c.n / top), mine: c.level === row.score.level, fill: fill(c.level) }));
}
</script>

<template>
  <template v-if="m.cards.length">
    <p class="sub rc-sum">
      {{ rated.length }} {{ rated.length === 1 ? "scorecard" : "scorecards" }}<template v-if="checks.all"> · {{ checks.pass }} of {{ checks.all }} checks pass</template><template v-if="rated.some(r => r.spread)"> · bars show every {{ oneWord }}'s level</template>
    </p>
    <div class="report-card">
      <div class="rc-cols" aria-hidden="true"><span>Scorecard</span><span>Level</span><span>Among {{ kindWord }}</span><span>Checks</span><span>Next</span></div>
      <template v-for="g in groups" :key="g.key">
        <h4 class="rc-group" :data-group="g.key">{{ g.title }}<span v-if="g.key === 'judged'" class="judged-mark" aria-hidden="true"> ✦</span></h4>
        <details v-for="r in g.rows" :key="r.name" class="rc-row" :open="r.name === firstOpen" :data-scorecard="r.name">
          <summary>
            <span class="rc-name"><b>{{ title(data, r.name) }}</b><small v-if="r.here.judged && r.here.measured" class="judged-n">✦ {{ r.here.judged }} agent-judged</small></span>
            <span class="rc-level"><span v-if="r.unrun.length" class="lvl none" :title="r.unrunWords">not established</span><LevelPill v-else :level="r.score.level" :unassessed="r.unjudged" :unrun="r.unrun" /></span>
            <span class="rc-spread">
              <svg v-if="r.spread" :width="r.spread.counts.length * BAR" height="22" :viewBox="`0 0 ${r.spread.counts.length * BAR} 22`" role="img" :aria-label="r.spread.counts.map(c => c.n + ' at ' + c.level).join(', ')">
                <rect v-for="b in bars(r)" :key="b.level" :x="b.x" :width="BAR - 3" :y="22 - b.h" :height="b.h" :fill="b.fill" :class="{ mine: b.mine }" />
              </svg>
              <small v-if="r.spread">{{ r.spread.words }}</small>
            </span>
            <span class="rc-checks"><span class="ticks" aria-hidden="true"><i v-for="t in r.ticks" :key="t.rule" :class="t.state" :title="t.title"></i></span><small>{{ r.pass }} of {{ r.ticks.length }} pass</small></span>
            <span class="rc-next">{{ r.nextText }}</span>
          </summary>
          <div class="rc-body">
            <p v-if="!r.score.rules" class="sub">Rule details require access.</p>
            <NextStep v-else :sc="r.sc" :score="r.score" />
            <RuleResults :sc="r.sc" :score="r.score" :sc-name="r.name" :unjudged="r.unjudged" :id="id" />
            <p class="sub rc-link"><a :href="hrefTo('scorecard/' + enc(r.name))">{{ title(data, r.name) }}</a>: every {{ oneWord }} on this scorecard.</p>
          </div>
        </details>
      </template>
      <template v-if="comparisons.length">
        <h4 class="rc-group" data-group="compare">Comparisons</h4>
        <div v-for="c in comparisons" :key="c.name" class="rc-row rc-compare"><a :href="hrefTo('compare/' + enc(c.name))">{{ title(data, c.name) }}</a> <StandingChip :standing="c.standing" :text="c.chip" /><span class="sub">{{ c.sub }}</span></div>
      </template>
    </div>
    <p v-if="skipped.length" class="sub rc-skipped">Not in scope: <template v-for="(r, i) in skipped" :key="r.name">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(r.name))">{{ title(data, r.name) }}</a></template> <LevelBadge level="skipped" /></p>
    <BasisKey v-if="m.total.all" :counts="m.bases" noun="check" />
  </template>
  <div v-else class="empty">No scorecard results to display.</div>
</template>
