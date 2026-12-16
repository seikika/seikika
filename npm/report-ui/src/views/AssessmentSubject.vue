<script setup lang="ts">
/**
 * What an assessment judged: the entity, linked to its catalog page, with its summary, featured facts
 * and its level on each scorecard that rates it.
 */
import { computed } from "vue";
import LevelBadge from "@seikika/ui/components/LevelBadge.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { fieldValue, kindDisplay } from "../lib/kind-display";
import { kindTitle } from "../lib/kinds";
import { hrefTo } from "../lib/nav";
import { shortId, title } from "../lib/rings";
import { catalogEntityPath } from "../lib/routes";
import type { CatalogReport } from "../types";
import { definitionOf } from "../entity-page/definition";
import { testGaps } from "../lib/standard-panel";
import EntityFacts from "./EntityFacts.vue";

const props = defineProps<{ data: CatalogReport; id?: string; subject?: string; name?: string; review?: boolean }>();
const kind = computed(() => props.id ? Object.keys(props.data.catalog || {}).find(k => props.data.catalog[k].includes(props.id!)) : undefined);
const href = computed(() => props.id && kind.value ? hrefTo(catalogEntityPath(props.data, props.id)) : undefined);
const scorecard = computed(() => {
  if (!props.id || props.data.publicCatalog) return undefined;
  const def = definitionOf({data:props.data,id:props.id});
  return def?.kind === "scorecard" ? def : undefined;
});
const gaps = computed(() => testGaps(props.data,props.id,scorecard.value));
const summary = computed(() => {
  if (!props.id || !kind.value) return "";
  const fields = { ...props.data.entities?.[props.id]?.fields, ...props.data.entityOverview?.[props.id] };
  const value = fieldValue(fields, kindDisplay(props.data, kind.value).summary);
  return typeof value === "string" ? value : "";
});
const levels = computed(() => props.id ? Object.keys(props.data.scorecards || {})
  .flatMap(n => {
    const score = props.data.scores[n]?.[props.id!];
    return score && score.level !== "skipped" ? [{ name: n, title: title(props.data, n), level: score.level, href: hrefTo("scorecard/" + encodeURIComponent(n)) }] : [];
  })
  .sort((a, b) => a.title.localeCompare(b.title)) : []);
</script>

<template>
  <SectionCard :title="review ? 'Assessment reviewed' : 'Subject'" heading="h3" class="assessment-subject">
    <p class="assessment-subject-name">
      <a v-if="href" :href="href">{{ name || shortId(id!) }}</a>
      <span v-else>{{ name || subject || "Subject unavailable" }}</span>
      <span v-if="kind" class="assessment-muted"> · {{ kindTitle(data, kind) }}</span>
    </p>
    <code v-if="id || subject" class="assessment-subject-id">{{ id || subject }}</code>
    <p v-if="summary" class="assessment-subject-summary">{{ summary }}</p>
    <p v-if="!id && subject" class="assessment-muted">This entity is not in the catalog of this snapshot.</p>
    <p v-if="gaps">{{ gaps }}</p>
    <component :is="scorecard ? 'details' : 'div'" :key="id">
      <summary v-if="scorecard">Scorecard facts and ratings</summary>
      <p v-if="scorecard">“Tested” means a test names this scorecard. It does not establish coverage of every rule.</p>
      <EntityFacts v-if="id && kind" :data="data" :id="id" :kind="kind" />
      <ul v-if="levels.length" class="assessment-subject-levels" aria-label="Levels of the subject">
        <li v-for="item in levels" :key="item.name"><a :href="item.href">{{ item.title }}</a><LevelBadge :level="item.level" /></li>
      </ul>
    </component>
    <p v-if="href && scorecard"><a :href="href + '?panel=quality'">Review scorecard quality →</a></p>
    <p v-else-if="href"><a :href="href">{{ review ? "Open the reviewed assessment →" : "Open " + (name || shortId(id!)) + " in the catalog →" }}</a></p>
  </SectionCard>
</template>
