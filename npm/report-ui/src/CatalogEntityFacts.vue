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
import { fieldLabel } from "./lib/kind-display";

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
].map(entry => ({ ...entry, common: common(entry.detail) })));
const primary = computed(() => props.data.entitySources?.[props.id]?.source);
const entityLink = (id: string) => props.summary.kindOf[id] ? hrefTo(catalogEntityPath(props.data, id)) : "";
/** The source most fields came from, said once above the list; a row names its source only when it
 * differs. `marked` says whether any row does. */
function common(detail: ReportEntity | undefined): { source?: string; marked: boolean } {
  const names = Object.keys(detail?.fields ?? {});
  const counts = new Map<string, number>();
  for (const name of names) {
    const source = detail?.provenance?.[name];
    if (typeof source === "string") counts.set(source, (counts.get(source) ?? 0) + 1);
  }
  const [top] = [...counts].sort((a, b) => b[1] - a[1]);
  const source = top && top[1] * 2 > names.length ? top[0] : undefined;
  const marked = Boolean(source) && names.some(name => typeof detail?.provenance?.[name] === "string" && detail.provenance[name] !== source);
  return { source, marked };
}
const described = (name: string) => props.data.kinds?.[props.summary.kindOf[props.id]]?.fields?.[name]?.description ?? undefined;
function edges(detail: ReportEntity): RelationEdge[] {
  const target = (id: string) => ({ id, label: props.data.entitySources?.[id]?.original ?? id, href: entityLink(id) || undefined });
  return labelEdges([
    ...(detail.relations?.in ?? []).map(edge => ({ direction: "incoming" as const, relation: edge.relation, ...target(edge.from) })),
    ...(detail.relations?.out ?? []).map(edge => ({ direction: "outgoing" as const, relation: edge.relation, ...target(edge.to) })),
  ], props.labels);
}
</script>

<template>
  <div v-for="{ detail, original, source, common: shared } in details" :key="source ?? original" class="report-entity-details">
    <SectionCard v-if="part !== 'relations' && (detail && Object.keys(detail.fields).length || source)" :heading="heading"
      :title="source ? 'Fields from ' + data.sources?.[source]?.title : details.length > 1 ? 'Inventory fields' : 'Fields'">
      <p v-if="source" class="sub">{{ sourceLabel(data, source) }} · <code>{{ original }}</code></p>
      <p v-else-if="details.length > 1" class="sub">{{ sourceLabel(data, primary) }}</p>
      <p v-if="shared.source" class="sub">Values from {{ shared.source }}<template v-if="shared.marked">, except where marked</template></p>
      <dl>
        <template v-for="(value, name) in detail?.fields" :key="name">
          <dt :data-field="name" :title="[String(name), described(String(name))].filter(Boolean).join(': ')">{{ fieldLabel(String(name)) }}</dt><dd :data-source="detail?.provenance?.[name]"><CatalogField :entity-id="id" :kind="summary.kindOf[id]" :field="String(name)" :value="value" :entity-href="entityLink" />
            <small v-if="detail?.provenance?.[name] && detail.provenance[name] !== shared.source" class="sub"> · {{ detail.provenance[name] }}</small></dd>
        </template>
      </dl>
    </SectionCard>
    <SectionCard v-if="part !== 'fields' && detail && edges(detail).length" title="Related entities" :heading="heading">
      <RelationGraph :subject="source ? original : undefined" :edges="edges(detail)" />
    </SectionCard>
  </div>
</template>
