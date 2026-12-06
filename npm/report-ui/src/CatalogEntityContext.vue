<script setup lang="ts">
import { hrefTo } from "./lib/nav";
import { computed } from "vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { entityContext } from "./lib/entity-context";
import { trackPath } from "./lib/routes";
import type { ReportData } from "./types";

const props = defineProps<{ data: ReportData; id: string; heading?: "h2" | "h3" | "h4" }>();
const context = computed(() => entityContext(props.data, props.id));
const editorial = computed(() => context.value.editorial);
const campaigns = computed(() => context.value.campaigns);
const tracks = computed(() => context.value.tracks);
</script>

<template>
  <SectionCard v-if="editorial" title="Writing assessment" :heading="heading">
    <p>{{ editorial.label }}</p>
    <a v-if="editorial.run" :href="hrefTo('assessment/' + encodeURIComponent(editorial.run))">Read verdicts and evidence</a>
    <a v-else-if="editorial.rubric" :href="hrefTo('rubric/' + encodeURIComponent(editorial.rubric))">View rubric and coverage</a>
  </SectionCard>
  <SectionCard v-if="campaigns.length || tracks.length" title="Campaigns and tracks" class="entity-context-links" :heading="heading">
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
