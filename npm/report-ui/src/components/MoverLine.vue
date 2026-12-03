<script setup lang="ts">
/**
 * The verified step that moves a track's percentage most, as a sentence (`moverBits`). The same step
 * leads the overview and the track card. The basis badge stays off it: in the sentence it splits the
 * rule from the verb.
 */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import type { ReportData } from "../types";
import { levelName, namedAtIds, points, ruleWords, type Mover } from "../lib/campaigns";
import { enc } from "../lib/href";
import { kindCount } from "../lib/kinds";
import { title } from "../lib/rings";
import { plural } from "../lib/words";
import NamedAt from "./NamedAt.vue";

const props = defineProps<{ data: ReportData; mover: Mover }>();
const view = computed(() => {
  const b = props.mover;
  const rule = b.rule;
  const exact = !!rule && rule[1] === b.n;
  const kind = ((props.data.scorecards || {})[b.r.name] || {}).kind;
  return {
    rule,
    exact,
    named: exact ? namedAtIds(props.data, b.r.name, b.below) : null,
    entities: plural(b.n, "entity", "entities") + " at " + levelName(b.below),
    // Naming the entities dropped the count, so a reader had to open the campaign to learn how many.
    count: kind ? kindCount(props.data, kind, b.n) : plural(b.n, "entity", "entities"),
    verb: b.n === 1 ? " needs " : " need ",
    gain: " The track gains about " + points(b.gain) + " on this track's ring.",
  };
});
const card = computed(() => ({ href: hrefTo("scorecard/" + enc(props.mover.r.name)), text: title(props.data, props.mover.r.name) }));
const ruleHref = computed(() => view.value.rule ? hrefTo("rule/" + enc(props.mover.r.name) + "/" + enc(view.value.rule[0])) : "");
</script>

<template>
  <template v-if="view.named">{{ view.count + ", " }}<NamedAt :ids="view.named" />{{ ", on " }}<a :href="card.href">{{ card.text }}</a>{{ view.verb }}<a v-if="view.rule" :href="ruleHref">{{ ruleWords(mover.r.name, view.rule[0]) }}</a>{{ "." + view.gain }}</template>
  <template v-else-if="view.exact">{{ view.entities + " on " }}<a :href="card.href">{{ card.text }}</a>{{ view.verb }}<a v-if="view.rule" :href="ruleHref">{{ ruleWords(mover.r.name, view.rule[0]) }}</a>{{ "." + view.gain }}</template>
  <template v-else>{{ "Lift " + view.entities + " to " + levelName(mover.top) + " on " }}<a :href="card.href">{{ card.text }}</a><template
    v-if="view.rule">{{ ". " + view.rule[1] + (view.rule[1] === 1 ? " needs " : " need ") }}<a :href="ruleHref">{{ ruleWords(mover.r.name, view.rule[0]) }}</a>{{ " first." }}</template><template v-else>.</template>{{ view.gain }}</template>
</template>
