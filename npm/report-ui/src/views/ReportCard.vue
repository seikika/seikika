<script setup lang="ts">
/**
 * An entity's report card: the verdict in a sentence, then one row per scorecard that rates it,
 * grouped by who checks it (tools, agents, the meta-standards, comparisons). A row shows the level,
 * a mark per check grouped by level, and how many pass. It opens to the ladder, which says why the
 * level holds, then each failing rule with its fix and evidence (`LevelLadder`, `RuleResults`).
 * Rows start folded; what to do next is the next-steps block's, so it is not repeated here.
 */
import { computed } from "vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import BasisKey from "../components/BasisKey.vue";
import LevelBadge from "../components/LevelBadge.vue";
import StandingChip from "../components/StandingChip.vue";
import { basisOf } from "../lib/basis";
import { entityScores } from "../lib/entity-scores";
import { scoredNothing } from "../lib/levels";
import { enc } from "../lib/href";
import { hrefTo } from "../lib/nav";
import { levelSpread } from "../lib/peers";
import { productName, title } from "../lib/rings";
import { isComparative } from "../lib/rules";
import { cardStanding, standingSentence } from "../lib/standing";
import type { Summary } from "../lib/summary";
import { unassessedIn } from "../lib/tracks";
import { kindCount, kindNoun } from "../lib/kinds";
import type { ReportData } from "../types";
import LevelLadder from "./LevelLadder.vue";
import RuleResults from "./RuleResults.vue";

const props = defineProps<{ data: ReportData; summary: Summary; id: string }>();
const m = computed(() => entityScores(props.data, props.summary, props.id));
const kindWord = computed(() => (m.value.kind ? kindNoun(props.data, m.value.kind) : "entities"));
const oneWord = computed(() => (m.value.kind ? kindCount(props.data, m.value.kind, 1).replace(/^1 /, "") : "entity"));

const rows = computed(() => m.value.cards.filter(n => !isComparative(props.data, n)).map(name => {
  const D = props.data;
  const sc = D.scorecards[name];
  const score = D.scores[name][props.id];
  const standing = cardStanding(D, props.summary, props.id, name);
  const rules = Object.keys(score.rules || {}).filter(r => score.rules[r] !== "skipped");
  const judged = rules.filter(r => basisOf(sc.rules?.[r]) === "judged").length;
  const spread = standing.state === "skipped" ? null : levelSpread(D.scores[name], sc.levels || [], props.id);
  return {
    name, sc, score, standing, judged, measured: rules.length - judged,
    role: scorecardRole(sc),
    unjudged: unassessedIn(D, name, props.id),
    rank: rankWords(spread),
  };
}));
type Row = (typeof rows.value)[number];
/** Where the entity stands among its kind on one scorecard, in words: how many rank higher, if any. */
function rankWords(spread: ReturnType<typeof levelSpread>): string {
  if (!spread) return "";
  return spread.ahead ? spread.ahead + " of " + spread.total + " " + kindWord.value + " rank higher" : spread.words;
}
const comparisons = computed(() => m.value.cards.filter(n => isComparative(props.data, n)).map(name => {
  const c = (props.data.comparisons || {})[name];
  const peer = (c.peers || [])[0];
  const v = (c.verdict || {})[peer];
  const who = productName(props.data, c.subject, c.titles);
  return { name, standing: v, chip: who + " " + (v || "unknown"), sub: who + " vs " + productName(props.data, peer, c.titles) };
}));
const rated = computed(() => rows.value.filter(r => r.standing.state !== "skipped"));
const groups = computed(() => {
  const standard = rated.value.filter(r => r.role !== "meta");
  const judged = (r: Row) => r.judged > 0 && r.measured === 0;
  return [
    { key: "tools", title: "Checked by tools", rows: standard.filter(r => !judged(r)) },
    { key: "judged", title: "Judged by agents", rows: standard.filter(judged) },
    { key: "meta", title: "Meta-standards", rows: rated.value.filter(r => r.role === "meta") },
  ].filter(g => g.rows.length);
});
const skipped = computed(() => rows.value.filter(r => r.standing.state === "skipped" && !scoredNothing(props.data, r.name)));
const sentence = computed(() => standingSentence(rows.value.map(r => r.standing), n => title(props.data, n)));
const vacuous = (r: Row) => r.standing.reason === "review" ? "unjudged" as const : "unrun" as const;
</script>

<template>
  <template v-if="m.cards.length">
    <p v-if="sentence" class="rc-verdict">{{ sentence }}</p>
    <div v-if="groups.length || comparisons.length" class="report-card">
      <div v-if="groups.length" class="rc-cols" aria-hidden="true"><span>Scorecard</span><span>Level</span><span>Checks by level</span><span>Passing</span></div>
      <template v-for="g in groups" :key="g.key">
        <h4 class="rc-group" :data-group="g.key">{{ g.title }}<span v-if="g.key === 'judged'" class="judged-mark" aria-hidden="true"> ✦</span></h4>
        <details v-for="r in g.rows" :key="r.name" class="rc-row" :data-scorecard="r.name" :data-state="r.standing.state">
          <summary>
            <span class="rc-name"><b>{{ title(data, r.name) }}</b><small v-if="r.judged && r.measured" class="judged-n">✦ {{ r.judged }} agent-judged</small><small v-if="r.rank">{{ r.rank }}</small></span>
            <span class="rc-level"><LevelBadge v-if="r.standing.state === 'unconfirmed'" :level="r.standing.level" :vacuous="vacuous(r)"
              :label="'level ' + r.standing.rung + ', unconfirmed'" /><LevelBadge v-else :level="r.standing.level" /><small v-if="r.standing.state === 'unconfirmed'" class="rc-unconfirmed">unconfirmed</small></span>
            <span class="rc-marks"><LevelLadder :sc="r.sc" :score="r.score" :sc-name="r.name" :unjudged="r.unjudged" :standing="r.standing" compact /></span>
            <span class="rc-checks"><small v-if="r.standing.checks">{{ r.standing.pass }} of {{ r.standing.checks }} pass</small><small v-else-if="!r.score.rules">Restricted</small></span>
          </summary>
          <div class="rc-body">
            <p v-if="!r.score.rules" class="sub">Rule details require access.</p>
            <template v-else>
              <LevelLadder :sc="r.sc" :score="r.score" :sc-name="r.name" :unjudged="r.unjudged" :standing="r.standing" />
              <RuleResults :data="data" :sc="r.sc" :score="r.score" :sc-name="r.name" :unjudged="r.unjudged" :id="id" no-passes />
            </template>
            <p class="sub rc-link"><a :href="hrefTo('scorecard/' + enc(r.name))">{{ title(data, r.name) }}</a>: every {{ oneWord }} on this scorecard.</p>
          </div>
        </details>
      </template>
      <template v-if="comparisons.length">
        <h4 class="rc-group" data-group="compare">Comparisons</h4>
        <div v-for="c in comparisons" :key="c.name" class="rc-row rc-compare"><a :href="hrefTo('compare/' + enc(c.name))">{{ title(data, c.name) }}</a> <StandingChip :standing="c.standing" :text="c.chip" /><span class="sub">{{ c.sub }}</span></div>
      </template>
    </div>
    <p v-if="m.total.all" class="sub rc-legend"><span><b class="o-pass" aria-hidden="true">✓</b> passes</span><span><b class="o-fail" aria-hidden="true">✕</b> fails</span><span><b class="o-unrun" aria-hidden="true">?</b> didn't run</span><span><b class="o-review" aria-hidden="true">◇</b> not assessed</span><span v-if="skipped.length" class="rc-skipped">Not in scope: <template v-for="(r, i) in skipped" :key="r.name">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(r.name))">{{ title(data, r.name) }}</a></template></span></p>
    <p v-else-if="skipped.length" class="sub rc-skipped">Not in scope: <template v-for="(r, i) in skipped" :key="r.name">{{ i ? ", " : "" }}<a :href="hrefTo('scorecard/' + enc(r.name))">{{ title(data, r.name) }}</a></template></p>
    <details v-if="m.total.all" class="rc-basis"><summary>Tool-checked or agent-judged?</summary><BasisKey :counts="m.bases" noun="check" /></details>
  </template>
  <div v-else class="empty">No scorecard results to display.</div>
</template>
