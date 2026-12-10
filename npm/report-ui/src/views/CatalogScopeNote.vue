<script setup lang="ts">
/** Why some entities of a rated kind carry no level: each scorecard on the kind that limits itself with appliesTo. */
import { targetKinds } from "../lib/scorecard-target";
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import { enc } from "../lib/href";
import { countsFor } from "../lib/roles";
import { fmt, plural } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; kind: string; n: number }>();
const scoped = computed(() => Object.entries(props.data.scorecards || {}).filter(([name, card]) =>
  card.appliesTo && targetKinds(card).includes(props.kind) && countsFor(props.data, props.kind, name)));
const who = computed(() => plural(props.n, "entity is", "entities are"));
</script>

<template>
  <p v-if="!scoped.length" class="sub">{{ fmt(n) + " " + who.replace(/^\d+ /, "") + " not scored: no scorecard on this kind has produced a level for them in this build." }}</p>
  <p v-else class="sub scope-note"><b>{{ who.replace(/^\d+/, fmt(n)) + " not scored" }}</b>{{ ": they fall outside the scope that " }}<template v-for="(e, i) in scoped" :key="e[0]">{{ i ? (i === scoped.length - 1 ? " and " : ", ") : "" }}<a :href="hrefTo('scorecard/' + enc(e[0]))">{{ e[1].title || e[0] }}</a></template>{{ " sets for itself. " }}<details class="scope-rule">
    <summary>Show the scope rule</summary>
    <div v-for="e in scoped" :key="e[0]"><span>{{ (e[1].title || e[0]) + " applies where " }}</span><code>{{ e[1].appliesTo }}</code></div>
  </details></p>
</template>
