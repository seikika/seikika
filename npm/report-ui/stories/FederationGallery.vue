<script setup lang="ts">
/**
 * Every federated entity page in `fixtures/federation-pages.json`: for each scenario and each
 * portal that composes others, every entity it lists, laid out from its guide page. The probe
 * checks each one renders, with no block error (entity-pages.md §7 step 6).
 */
import { computed } from "vue";
import EntityBody from "../src/entity-page/EntityBody.vue";
import type { BlockContext } from "../src/entity-page/types";
import { summarize } from "../src/lib/summary";
import type { CatalogReport, ReportData } from "../src/types";

const props = defineProps<{ reports: Record<string, Record<string, ReportData>> }>();
const pages = computed(() => Object.entries(props.reports).flatMap(([scenario, portals]) =>
  Object.entries(portals).flatMap(([portal, report]) => {
    const data: CatalogReport = { metaDetails: {}, ...report };
    const summary = summarize(data);
    const spec = data.pageTemplates?.guide;
    return Object.keys(data.views ?? {}).map(id => {
      const entity = data.entities?.[id];
      const name = entity?.fields?.name;
      const ctx: BlockContext = { data, summary, id, kind: summary.kindOf[id] ?? "", title: typeof name === "string" ? name : id };
      return { key: `${scenario}/${portal}/${id}`, scenario, portal, ctx, spec };
    });
  })));
</script>

<template>
  <h1>Every federated page</h1>
  <p>{{ pages.length }} pages: each portal that composes others, every entity it lists.</p>
  <article v-for="p in pages" :key="p.key" class="federated-page entity-body" :data-page="p.key">
    <h2>{{ p.scenario }} · {{ p.portal }} · <code>{{ p.ctx.id }}</code></h2>
    <EntityBody v-if="p.spec" :spec="p.spec" :ctx="p.ctx" />
  </article>
</template>

<style scoped>
.federated-page { border-top: 1px solid var(--line); padding-block: 16px; }
.federated-page h2 { font-size: 16px; overflow-wrap: anywhere; }
</style>
