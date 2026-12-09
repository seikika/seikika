<script setup lang="ts">
/**
 * An entity's results on every scorecard that rates it: the basis key, where agents judge it, then one
 * block per scorecard with its next step and rules. Its parent supplies the enclosing section.
 */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import BasisIcon from "../components/BasisIcon.vue";
import BasisKey from "../components/BasisKey.vue";
import LevelBadge from "../components/LevelBadge.vue";
import LevelPill from "../components/LevelPill.vue";
import StandingChip from "../components/StandingChip.vue";
import { unrunIn, unrunWords } from "../lib/bars";
import { basisOf } from "../lib/basis";
import { entityScores } from "../lib/entity-scores";
import { enc } from "../lib/href";
import { productName, title } from "../lib/rings";
import { isComparative, ruleTitle } from "../lib/rules";
import type { Summary } from "../lib/summary";
import { unassessedIn } from "../lib/tracks";
import type { ReportData } from "../types";
import NextStep from "./NextStep.vue";
import RuleResults from "./RuleResults.vue";

const props = defineProps<{ data: ReportData; summary: Summary; id: string }>();
const m = computed(() => entityScores(props.data, props.summary, props.id));
const anyMeta = computed(() => m.value.cards.some(n => scorecardRole(props.data.scorecards[n]) === "meta"));
const blocks = computed(() => m.value.cards.map(name => {
  const D = props.data;
  if (isComparative(D, name)) {
    const c = (D.comparisons || {})[name];
    const peer = (c.peers || [])[0];
    const v = (c.verdict || {})[peer];
    const whoSubject = productName(D, c.subject, c.titles);
    return { name, compare: true as const, standing: v, chip: whoSubject + " " + (v || "unknown"), sub: "comparison · " + whoSubject + " vs " + productName(D, peer, c.titles) };
  }
  const sc = D.scorecards[name];
  const score = D.scores[name][props.id];
  const here = { measured: 0, judged: 0 };
  const judged: string[] = [];
  for (const r of Object.keys(score.rules || {})) {
    const b = basisOf((sc.rules || {})[r]);
    here[b]++;
    if (b === "judged") judged.push(r);
  }
  return { name, compare: false as const, sc, score, here, judged, role: scorecardRole(sc), unrun: unrunIn(sc, score), unjudged: unassessedIn(D, name, props.id) };
}));
const judgedAt = computed(() => blocks.value.flatMap(b => !b.compare && b.judged.length && b.score.level !== "skipped" ? [{ name: b.name, rules: b.judged }] : []));
const blockEls: Record<string, HTMLElement> = {};
function jumpTo(name: string) {
  const block = blockEls[name];
  if (!block) return;
  block.scrollIntoView({ behavior: "smooth", block: "start" });
  const h = block.querySelector<HTMLElement>("h3 a");
  if (h) h.focus({ preventScroll: true });
}
</script>

<template>
  <BasisKey v-if="m.total.all" :counts="m.bases" noun="check" />
  <p v-if="judgedAt.length" class="sub judged-list"><b>Agent-judged here: </b><span v-for="(j, i) in judgedAt" :key="j.name">{{ i ? "; " : "" }}<button class="link" @click="jumpTo(j.name)">{{ title(data, j.name) }}</button>{{ " (" + j.rules.map(r => ruleTitle(j.name, r)).join(", ") + ")" }}</span></p>
  <div v-if="m.cards.length">
    <template v-for="b in blocks" :key="b.name">
      <div v-if="b.compare" class="sc-block">
        <div class="head"><div><h3 class="sct"><a :href="hrefTo('compare/' + enc(b.name))">{{ title(data, b.name) }}</a></h3>{{ " " }}<StandingChip :standing="b.standing" :text="b.chip" /></div><span class="sub">{{ b.sub }}</span></div>
      </div>
      <div v-else :ref="el => { if (el) blockEls[b.name] = el as HTMLElement }" class="sc-block">
        <div class="head">
          <div><h3 class="sct"><RoleMark v-if="anyMeta && b.role" :role="b.role" /><a :href="hrefTo('scorecard/' + enc(b.name))">{{ title(data, b.name) }}</a></h3>{{ " " }}<LevelBadge v-if="b.score.level === 'skipped'" :level="b.score.level" /><span
            v-else-if="b.unrun.length" class="lvl none" :title="unrunWords(b.sc, b.unrun)">not established</span><LevelPill v-else :level="b.score.level" :unassessed="b.unjudged" :unrun="b.unrun" /></div>
          <span class="sub">{{ b.name + (b.here.measured || b.here.judged ? " · " : "") }}<span v-if="b.here.measured"><BasisIcon basis="measured" />{{ " " + b.here.measured + " measured" }}</span>{{ b.here.measured && b.here.judged ? " · " : "" }}<span v-if="b.here.judged" class="judged-n"><BasisIcon basis="judged" />{{ " " + b.here.judged + " agent-judged" }}</span></span>
        </div>
        <p v-if="!b.score.rules && b.score.level !== 'skipped'" class="sub">Rule details require access.</p>
        <div v-else-if="b.score.level === 'skipped'" class="sub">Not in this scorecard's scope.</div>
        <NextStep v-else :sc="b.sc" :score="b.score" />
        <RuleResults :data="data" :sc="b.sc" :score="b.score" :sc-name="b.name" :unjudged="b.unjudged" :id="id" />
      </div>
    </template>
  </div>
  <div v-else class="empty">No scorecard results to display.</div>
</template>
