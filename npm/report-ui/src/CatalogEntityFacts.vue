<script setup lang="ts">
import { hrefTo } from "./lib/nav";
import { computed } from "vue";
import CatalogField from "./extensions/CatalogField.vue";
import RelationGraph from "@seikika/ui/components/RelationGraph.vue";
import type { RelationEdge } from "@seikika/ui/relations";
import type { ReportEntity } from "./types";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import type { CatalogReport } from "./types";
import type { Summary } from "./lib/summary";
import { catalogEntityPath } from "./lib/routes";
import { sourceLabel } from "./lib/federation";
import { labelEdges, type RelationLabels } from "./lib/relation-labels";

const props = defineProps<{
  data: CatalogReport; summary: Summary; id: string;
  /** Only the fields or only the related entities. Both when left out. */
  part?: "fields" | "relations";
  heading?: "h2" | "h3" | "h4";
  /** The kind's relation labels (`^name` for the inbound side); `false` leaves a relation out. */
  labels?: RelationLabels;
}>();
const details = computed(() => [
  { original: props.id, source: undefined, detail: props.data.entities?.[props.id] },
  ...(props.data.entityObservations?.[props.id] ?? []),
]);
const primary = computed(() => props.data.entitySources?.[props.id]?.source);
const entityLink = (id: string) => props.summary.kindOf[id] ? hrefTo(catalogEntityPath(props.data, id)) : "";
function edges(detail: ReportEntity): RelationEdge[] {
  const target = (id: string) => ({ id, label: props.data.entitySources?.[id]?.original ?? id, href: entityLink(id) || undefined });
  return labelEdges([
    ...(detail.relations?.in ?? []).map(edge => ({ direction: "incoming" as const, relation: edge.relation, ...target(edge.from) })),
    ...(detail.relations?.out ?? []).map(edge => ({ direction: "outgoing" as const, relation: edge.relation, ...target(edge.to) })),
  ], props.labels);
}
</script>

<template>
  <div v-for="{ detail, original, source } in details" :key="source ?? original" class="report-entity-details">
    <SectionCard v-if="part !== 'relations' && (detail && Object.keys(detail.fields).length || source)" :heading="heading"
      :title="source ? 'Fields from ' + data.sources?.[source]?.title : details.length > 1 ? 'Inventory fields' : 'Fields'">
      <p v-if="source" class="sub">{{ sourceLabel(data, source) }} · <code>{{ original }}</code></p>
      <p v-else-if="details.length > 1" class="sub">{{ sourceLabel(data, primary) }}</p>
      <dl>
        <template v-for="(value, name) in detail?.fields" :key="name">
          <dt>{{ name }}</dt><dd><CatalogField :entity-id="id" :kind="summary.kindOf[id]" :field="String(name)" :value="value" :entity-href="entityLink" />
            <small v-if="detail?.provenance?.[name]" class="sub"> · {{ detail.provenance[name] }}</small></dd>
        </template>
      </dl>
    </SectionCard>
    <SectionCard v-if="part !== 'fields' && detail && edges(detail).length" title="Related entities" :heading="heading">
      <RelationGraph :subject="data.entitySources?.[id]?.original ?? id" :edges="edges(detail)" />
    </SectionCard>
  </div>
</template>
