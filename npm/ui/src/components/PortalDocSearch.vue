<script setup lang="ts">
import { computed, ref } from "vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { usePortalRequest } from "../requests";
import type { ReportData } from "@seikika/astro-report/types";
import { findActions } from "../catalog";
import { documentHref } from "../document-nodes";
import PortalStatus from "./PortalStatus.vue";

/** Actions, pages and API operations that match a search, below the entities that do. */
const props = defineProps<{ data: ReportData; query: string; within?: Set<string> | null; /** Sources not read yet. */ reading?: number }>();
interface Found { type: string; entity: string; entityTitle: string; path: string; pageTitle: string; focus?: string; title: string; excerpt: { text: string; match: boolean }[] }
const LIMIT = 50;
/** Where the reader continues once a second try answers. */
const answer = ref<HTMLElement>();
const { result, reload } = usePortalRequest(() => props.query.trim()
  ? "/v1/search?" + new URLSearchParams({ q: props.query, type: "page,operation", limit: String(LIMIT) }) : null, { retryUnavailable: true });
const items = computed<Found[]>(() => {
  const all: Found[] = result.value?.status === 200 ? result.value.body.items : [];
  return props.within ? all.filter(item => props.within!.has(item.entity)) : all;
});
const actions = computed(() => findActions(props.data, props.query, 10));
/** The page and the entity a result is from, without repeating a name already shown. */
const place = (item: Found) => [...new Set([item.pageTitle, item.entityTitle])].filter(name => name !== item.title).join(" · ");
</script>

<template>
  <SectionCard v-if="actions.length" title="Create and request" heading="h3">
    <ul class="docs-results" aria-label="Actions that match">
      <li v-for="action in actions" :key="action.id"><a :href="action.href">{{ action.title }}</a><p v-if="action.detail">{{ action.detail }}</p></li>
    </ul>
  </SectionCard>
  <SectionCard v-if="query.trim()" title="Documentation and APIs" heading="h3">
    <PortalStatus v-if="result?.status !== 200" :result="result" loading="Searching documentation…" :next="() => answer" @retry="reload" />
    <p v-else-if="!items.length && reading" ref="answer" tabindex="-1" class="sub" role="status">No documentation read so far matches “{{ query }}”.</p>
    <p v-else-if="!items.length" ref="answer" tabindex="-1" class="sub" role="status">No documentation or API operations match “{{ query }}”.</p>
    <template v-else>
      <p v-if="result.body.total > LIMIT" class="sub" role="status">The best {{ LIMIT }} of {{ result.body.total }} matches. Add a word to narrow them.</p>
      <ul ref="answer" tabindex="-1" class="docs-results" aria-label="Documentation results">
        <li v-for="item in items" :key="item.entity + ' ' + item.path + ' ' + (item.focus ?? '')">
          <a :href="documentHref(item.entity, item.path, item.focus)">{{ item.title }}</a>
{{ " " }}<span class="sub">{{ place(item) }}</span>
          <p v-if="item.excerpt.length"><template v-for="(run, at) in item.excerpt" :key="at"><mark v-if="run.match">{{ run.text }}</mark><template v-else>{{ run.text }}</template></template></p>
        </li>
      </ul>
    </template>
  </SectionCard>
</template>
