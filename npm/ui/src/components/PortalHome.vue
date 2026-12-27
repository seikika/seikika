<script lang="ts">
/** The last table shown, and to whom. A reader who goes back finds it, and their row in it, before the next answer comes. */
let last: { viewer?: string | null; portal?: string; owned: Owned[] } | undefined;
</script>

<script setup lang="ts">
/** The top of the overview: what needs the reader, what their teams own, then the rest of the catalog. */
import { computed, shallowRef, watch } from "vue";
import type { ReportData } from "@seikika/astro-report/types";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { browsable, kindTitle } from "../catalog";
import { usePortalRequest } from "../requests";
import PortalAttention from "./PortalAttention.vue";
import PortalTeams, { type Owned } from "./PortalTeams.vue";

const props = defineProps<{ data: ReportData; visibleEntities: Record<string, string>; operates?: boolean; reading?: number; unreadable?: number; tick: number }>();
const emit = defineEmits<{ update: [] }>();
const { result, reload } = usePortalRequest(() => "/v1/views/home");
watch(() => props.data.snapshot, reload);
/** The last answer that fits a catalog this page has shown. It stays while a newer one is on its way, and the table with it. */
const fitting = shallowRef<Owned[] | undefined>(last && last.viewer === props.data.viewer && last.portal === props.data.portal ? last.owned : undefined);
watch(fitting, owned => { if (owned) last = { viewer: props.data.viewer, portal: props.data.portal, owned }; });
watch([result, () => props.data.snapshot], ([answer, snapshot], before) => {
  if (answer?.status !== 200) return;
  if (answer.snapshot === String(snapshot)) fitting.value = answer.body.owned;
  // The catalog moved on between the two reads. A new answer that does not fit asks for the newer catalog once.
  else if (answer !== before?.[0]) emit("update");
}, { immediate: true });
const owned = computed(() => fitting.value?.filter(item => Object.hasOwn(props.visibleEntities, item.id)));
/** Undefined while the answer is on its way. A request that failed is reported by the teams' own section. */
const known = computed(() => owned.value ?? (result.value && result.value.status !== 200 ? [] : undefined));
const rated = computed(() => Object.keys(props.data.scorecards).length > 0);
const kinds = computed(() => Object.entries(props.data.catalog).filter(([kind, ids]) => ids.length && browsable(props.data, kind))
  .map(([kind, ids]) => ({ kind, title: kindTitle(props.data, kind), count: ids.length, href: "#catalog/" + encodeURIComponent(kind) }))
  .sort((a, b) => b.count - a.count));
</script>

<template>
  <div class="view portal-home">
    <PortalAttention :data="data" :owned="known" :read-at="result?.body?.read_at ?? undefined" :operates="operates" :reading="reading" :unreadable="unreadable" :tick="tick" />
    <PortalTeams :data="data" :visible-entities="visibleEntities" :result="result" :owned="owned" :reading="reading" @retry="reload" />
    <SectionCard v-if="!rated && kinds.length" title="Browse the catalog" heading="h2">
      <ul class="portal-kinds">
        <li v-for="item in kinds" :key="item.kind"><a :href="item.href">{{ item.title }}</a> <span class="sub">{{ item.count }}</span></li>
      </ul>
      <p class="sub"><a href="#overview?view=guide">Software guide</a> explains each kind and lists what belongs to it.</p>
    </SectionCard>
  </div>
</template>
