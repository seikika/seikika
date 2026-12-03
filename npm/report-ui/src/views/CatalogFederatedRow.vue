<script setup lang="ts">
/** One entity of a federated catalog list: its title, where it came from and its level on each scorecard. */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import LevelPill from "../components/LevelPill.vue";
import { unrunIn } from "../lib/bars";
import { enc } from "../lib/href";
import { title } from "../lib/rings";
import { catalogEntityPath } from "../lib/routes";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport; entity: string; kind: string; kindCards: string[]; standard?: string; attribution: string }>();
const D = computed(() => props.data);
const heading = computed(() => (D.value.entityOverview?.[props.entity]?.title as string | undefined) ?? D.value.entitySources?.[props.entity]?.original ?? props.entity);
const unavailable = computed(() => props.kind === "Workflow" && typeof D.value.entities?.[props.entity]?.fields.auditError === "string");
const scores = computed(() => props.kindCards.flatMap(name => {
  const score = D.value.scores[name]?.[props.entity];
  return score ? [{ name, level: score.level, unrun: unrunIn(D.value.scorecards[name], score) }] : [];
}));
</script>

<template>
  <div class="federated-catalog-row">
    <div><a :href="hrefTo(catalogEntityPath(data, entity))">{{ heading }}</a><small class="sub">{{ attribution }}</small></div>
    <ul :class="standard ? 'federated-catalog-score' : undefined">
      <li v-for="s in scores" :key="s.name"><a v-if="!standard" :href="hrefTo('scorecard/' + enc(s.name))">{{ title(data, s.name) }}</a>{{ " " }}<span
        v-if="unavailable" class="sub">Audit unavailable</span><LevelPill v-else :level="s.level" :unrun="s.unrun" /></li>
    </ul>
  </div>
</template>
