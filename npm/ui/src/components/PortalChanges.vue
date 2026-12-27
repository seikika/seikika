<script setup lang="ts">
/** The days on which this entity's results changed, newest first. */
import { computed, ref } from "vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { usePortalRequest } from "../requests";

interface Change { day: string; scorecard: string; from: string; to: string; rules: { rule: string; from: string | null; to: string | null }[] }
const props = defineProps<{ id: string; snapshot?: string | number | null; titles?: Record<string, { title?: string | null; rules?: Record<string, { title?: string | null }> | null }> }>();
const SHOWN = 5;
const all = ref(false);
const { result } = usePortalRequest(() => "/v1/entities/" + encodeURIComponent(props.id) + "/history", { revalidate: true, scope: () => props.snapshot });
const changes = computed<Change[]>(() => result.value?.status === 200 ? result.value.body.changes : []);
const date = (day: string) => new Date(day + "T00:00:00Z").toLocaleDateString([], { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" });
</script>

<template>
  <SectionCard v-if="changes.length" title="Recent changes in results" heading="h3">
    <ul class="portal-changes">
      <li v-for="c in all ? changes : changes.slice(0, SHOWN)" :key="c.day + c.scorecard">
        <time :datetime="c.day" class="sub">{{ date(c.day) }}</time>{{ " " }}
        <a :href="'#scorecard/' + encodeURIComponent(c.scorecard)">{{ titles?.[c.scorecard]?.title || c.scorecard }}</a>{{ " " }}
        <span v-if="c.from !== c.to">went from {{ c.from }} to <strong>{{ c.to }}</strong></span><span v-else>stayed at {{ c.to }}</span>
        <ul v-if="c.rules.length" class="sub"><li v-for="r in c.rules" :key="r.rule">{{ titles?.[c.scorecard]?.rules?.[r.rule]?.title || r.rule }}: {{ r.to ?? "not checked" }}, was {{ r.from ?? "not checked" }}</li></ul>
      </li>
    </ul>
    <button v-if="changes.length > SHOWN" type="button" class="link" :aria-expanded="all" @click="all = !all">{{ all ? "Show fewer" : "Show all " + changes.length }}</button>
  </SectionCard>
</template>
