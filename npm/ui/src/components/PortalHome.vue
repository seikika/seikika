<script setup lang="ts">
/** The top of the overview: what the reader's teams own, then the rest of the catalog. */
import { computed } from "vue";
import type { ReportData } from "@seikika/astro-report/types";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { browsable, kindTitle } from "../catalog";
import PortalTeams from "./PortalTeams.vue";

const props = defineProps<{ data: ReportData; visibleEntities: Record<string, string> }>();
defineEmits<{ update: [] }>();
const rated = computed(() => Object.keys(props.data.scorecards).length > 0);
const kinds = computed(() => Object.entries(props.data.catalog).filter(([kind, ids]) => ids.length && browsable(props.data, kind))
  .map(([kind, ids]) => ({ kind, title: kindTitle(props.data, kind), count: ids.length, href: "#catalog/" + encodeURIComponent(kind) }))
  .sort((a, b) => b.count - a.count));
</script>

<template>
  <div class="view portal-home">
    <PortalTeams :data="data" :visible-entities="visibleEntities" @update="$emit('update')" />
    <SectionCard v-if="!rated && kinds.length" title="Browse the catalog" heading="h2">
      <ul class="portal-kinds">
        <li v-for="item in kinds" :key="item.kind"><a :href="item.href">{{ item.title }}</a> <span class="sub">{{ item.count }}</span></li>
      </ul>
      <p class="sub"><a href="#overview?view=guide">Software guide</a> explains each kind and lists what belongs to it.</p>
    </SectionCard>
  </div>
</template>
