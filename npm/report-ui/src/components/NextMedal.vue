<script setup lang="ts">
/**
 * A track's next step: the one that moves its percentage most, then the next medal on its weakest
 * scorecard with its gain stated, because a step below a scorecard's top level adds nothing (`nextMedalEl`).
 */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import type { ReportData } from "../types";
import { levelName, namedAtIds, nextMedal, ringMovers, ruleWords } from "../lib/campaigns";
import { enc } from "../lib/href";
import { isTop, title } from "../lib/rings";
import { plural } from "../lib/words";
import MoverLine from "./MoverLine.vue";
import MedalStep from "./MedalStep.vue";

const props = defineProps<{ data: ReportData; cards: readonly unknown[]; label?: string; why?: string }>();
const view = computed(() => {
  const D = props.data;
  const nm = nextMedal(D, props.cards);
  const tracked = Object.keys(D.tracks || {}).length > 0;
  const movers = tracked ? ringMovers(D, props.cards) : [];
  const verified = movers.find(m => !m.waits);
  const unverified = movers.find(m => m.waits && (!verified || m.gain > verified.gain));
  if (!nm && !verified) return null;
  const top = nm ? (((D.scorecards || {})[nm.name] || {}).levels || []).slice(-1)[0] : "";
  const atTop = nm ? isTop(D, nm.name, nm.up) : false;
  const note = !nm ? "" : atTop ? " That is its top level." : " Its top level is " + top + (tracked ? ", so this adds no points to the track's percentage until they reach it." : ".");
  const leadVerified = !!(verified && !(atTop && verified.r.name === nm?.name));
  if (!leadVerified && !nm) return null;
  return {
    nm,
    medal: nm && {
      href: hrefTo("scorecard/" + enc(nm.name)),
      title: title(D, nm.name),
      rule: nm.rule ? { href: hrefTo("rule/" + enc(nm.name) + "/" + enc(nm.rule)), text: ruleWords(nm.name, nm.rule) } : null,
      up: nm.up,
      n: nm.n,
      exact: !!nm.rule && nm.n === nm.low,
      named: nm.rule && nm.n === nm.low ? namedAtIds(D, nm.name, nm.floor) : null,
      entities: plural(nm.low, "entity", "entities") + " at " + nm.floor,
      verb: nm.low === 1 ? " needs " : " need ",
    },
    note,
    verified: leadVerified ? verified : undefined,
    unverified: unverified && {
      mover: unverified,
      href: hrefTo("scorecard/" + enc(unverified.r.name)),
      title: title(D, unverified.r.name),
      waits: { href: hrefTo("rule/" + enc(unverified.r.name) + "/" + enc((unverified.waits as [string, number])[0])), text: ruleWords(unverified.r.name, (unverified.waits as [string, number])[0]) },
    },
  };
});
</script>

<template>
  <div v-if="view" class="nextmedal">
    <template v-if="view.verified"><b>{{ label || "Next: " }}</b><MoverLine :data="data" :mover="view.verified" /><span v-if="why" class="sub">{{ why }}</span></template>
    <template v-else-if="view.medal"><b>{{ label || "Next medal: " }}</b><MedalStep :step="view.medal" /><span class="sub">{{ view.note + (why || "") }}</span></template>
    <details v-if="(view.verified && view.medal) || view.unverified" class="sub" style="margin-top:6px">
      <summary>Other steps</summary>
      <div v-if="view.verified && view.medal" class="sub mover"><b>{{ "Next medal: " }}</b><MedalStep :step="view.medal" />{{ view.note }}</div>
      <div v-if="view.unverified" class="sub mover"><b>Unverified, run a check first: </b>{{ plural(view.unverified.mover.n, "entity", "entities") + " at " + levelName(view.unverified.mover.below) + " on " }}<a :href="view.unverified.href">{{ view.unverified.title }}</a>{{ " may already meet " + levelName(view.unverified.mover.top) + ", but its check " }}<a :href="view.unverified.waits.href">{{ view.unverified.waits.text }}</a>{{ " was not run in this build, so the gain is unknown until it runs." }}</div>
    </details>
  </div>
</template>
