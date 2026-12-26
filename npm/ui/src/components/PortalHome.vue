<script setup lang="ts">
/** The top of the overview: what needs the reader, what their teams own, then the rest of the catalog. */
import { computed, watch } from "vue";
import type { ReportData } from "@seikika/astro-report/types";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { browsable, kindTitle } from "../catalog";
import { usePortalRequest } from "../requests";
import PortalAttention from "./PortalAttention.vue";
import PortalTeams, { type Owned } from "./PortalTeams.vue";

const props = defineProps<{ data: ReportData; visibleEntities: Record<string, string>; operates?: boolean; tick: number }>();
defineEmits<{ update: [] }>();
const { result, reload } = usePortalRequest(() => "/v1/views/home");
watch(() => props.data.snapshot, reload);
const owned = computed(() => {
  if (result.value?.status !== 200 || result.value.snapshot !== String(props.data.snapshot)) return;
  return (result.value.body.owned as Owned[]).filter(item => Object.hasOwn(props.visibleEntities, item.id));
});
/** Undefined while the answer is on its way. An answer that cannot be used is reported by the teams' own section. */
const known = computed(() => owned.value ?? (result.value ? [] : undefined));
const rated = computed(() => Object.keys(props.data.scorecards).length > 0);
const kinds = computed(() => Object.entries(props.data.catalog).filter(([kind, ids]) => ids.length && browsable(props.data, kind))
  .map(([kind, ids]) => ({ kind, title: kindTitle(props.data, kind), count: ids.length, href: "#catalog/" + encodeURIComponent(kind) }))
  .sort((a, b) => b.count - a.count));
</script>

<template>
  <div class="view portal-home">
    <PortalAttention :data="data" :owned="known" :read-at="result?.body?.read_at ?? undefined" :operates="operates" :tick="tick" />
    <PortalTeams :data="data" :visible-entities="visibleEntities" :result="result" :owned="owned" @retry="reload" @update="$emit('update')" />
    <SectionCard v-if="!rated && kinds.length" title="Browse the catalog" heading="h2">
      <ul class="portal-kinds">
        <li v-for="item in kinds" :key="item.kind"><a :href="item.href">{{ item.title }}</a> <span class="sub">{{ item.count }}</span></li>
      </ul>
      <p class="sub"><a href="#overview?view=guide">Software guide</a> explains each kind and lists what belongs to it.</p>
    </SectionCard>
  </div>
</template>
