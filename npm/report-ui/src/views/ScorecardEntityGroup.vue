<script setup lang="ts">
/**
 * Three or more entities with the same level, blockers and tally, folded into one row that opens to
 * them, with their names as links after it.
 */
import { plural } from "../lib/words";
import { computed, ref } from "vue";
import LevelBadge from "../components/LevelBadge.vue";
import LevelPill from "../components/LevelPill.vue";
import MemberLinks from "../components/MemberLinks.vue";
import { unrunIn } from "../lib/bars";
import { kindCount } from "../lib/kinds";
import { unassessedIn } from "../lib/tracks";
import type { ReportData, Score } from "../types";
import ScorecardEntityRow from "./ScorecardEntityRow.vue";
import ScorecardEntityTally from "./ScorecardEntityTally.vue";

const props = defineProps<{ data: ReportData; active: string; members: readonly [string, Score][]; worst: string }>();
const sc = computed(() => props.data.scorecards[props.active]);
const first = computed(() => props.members[0]);
const unjudged = computed(() => unassessedIn(props.data, props.active, first.value[0]));
const built = ref(false);
function toggle(event: Event) {
  if ((event.currentTarget as HTMLDetailsElement).open) built.value = true;
}
</script>

<template>
  <details class="ent ent-group" @toggle="toggle">
    <summary>
      <LevelBadge v-if="first[1].level === 'skipped'" :level="first[1].level" />
      <LevelPill v-else :level="first[1].level" :unassessed="unjudged" :unrun="unrunIn(sc, first[1])" :quiet="!unjudged" />
      <span class="name">{{ (sc.trait ? plural(members.length, "entity", "entities") : kindCount(data, sc.kind, members.length)) + " at " + (first[1].level === "none" ? "none" : first[1].level) }}<span class="tail"><span class="chev">›</span></span><small v-if="worst">{{ "one of them: " + worst }}</small></span>
      <ScorecardEntityTally :unjudged="unjudged" :sc="sc" :active="active" :score="first[1]" />
    </summary>
    <div v-if="built" class="ent-members"><ScorecardEntityRow v-for="[id, score] in members" :key="id" :data="data" :active="active" :id="id" :score="score" /></div>
  </details>
  <MemberLinks :ids="members.map(pair => pair[0])" />
</template>
