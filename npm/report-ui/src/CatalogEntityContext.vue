<script setup lang="ts">
import { hrefTo } from "./lib/nav";
import { computed } from "vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { assessmentIndex } from "./lib/assessments";
import { writingLabels, writingState } from "./lib/writing-review";
import { trackPath } from "./lib/routes";
import type { ReportData } from "./types";

const props = defineProps<{ data: ReportData; id: string }>();
const editorial = computed(() => {
  const state = writingState(props.data.entities?.[props.id]?.fields);
  if (!state) return;
  const source = props.data.entitySources?.[props.id]?.source ?? "local";
  const rubric = assessmentIndex(props.data).rubrics.find(item => item.definition.name === "writing-quality"
    && (props.data.entitySources?.[item.id]?.source ?? "local") === source);
  const run = rubric?.runs.find(item => item.subjectId === props.id);
  return { label: writingLabels[state], rubric: rubric?.id, run: run?.id };
});
const campaigns = computed(() => Object.entries(props.data.campaigns ?? {}).filter(([, campaign]) =>
  campaign.entities?.[props.id]));
const tracks = computed(() => {
  const scorecardTracks = Object.entries(props.data.scorecards).flatMap(([name, card]) =>
    props.data.scores[name]?.[props.id] && card.track ? [card.track] : []);
  const names = new Set([...scorecardTracks, ...campaigns.value.map(([, campaign]) => campaign.track)]);
  return [...names].filter((name): name is string => Boolean(name && props.data.tracks?.[name]));
});
</script>

<template>
  <SectionCard v-if="editorial" title="Writing assessment">
    <p>{{ editorial.label }}</p>
    <a v-if="editorial.run" :href="hrefTo('assessment/' + encodeURIComponent(editorial.run))">Read verdicts and evidence</a>
    <a v-else-if="editorial.rubric" :href="hrefTo('rubric/' + encodeURIComponent(editorial.rubric))">View rubric and coverage</a>
  </SectionCard>
  <SectionCard v-if="campaigns.length || tracks.length" title="Campaigns and tracks" class="entity-context-links">
    <ul>
      <li v-for="[name, campaign] in campaigns" :key="'campaign:' + name">
        <a :href="hrefTo('campaign/' + encodeURIComponent(name))">{{ campaign.title || name }}</a>
        <small class="sub"> · {{ campaign.entities?.[id]?.meeting ? 'Meets goal' : 'Below goal' }}</small>
      </li>
      <li v-for="name in tracks" :key="'track:' + name">
        <a :href="hrefTo(trackPath(data, name))">{{ data.tracks?.[name]?.title || name }}</a>
      </li>
    </ul>
  </SectionCard>
</template>
