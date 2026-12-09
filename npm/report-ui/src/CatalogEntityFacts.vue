<script setup lang="ts">
import { hrefTo } from "./lib/nav";
import { computed } from "vue";
import CatalogField from "./extensions/CatalogField.vue";
import FieldDescription from "./FieldDescription.vue";
import Provenance from "@seikika/ui/components/ValueProvenance.vue";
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
import { fieldTrace, isRedacted } from "./lib/field-provenance";

const props = defineProps<{
  data: CatalogReport; summary: Summary; id: string;
  /** Only the fields or only the related entities. Both when left out. */
  part?: "fields" | "relations";
  heading?: "h2" | "h3" | "h4";
  /** The kind's relation labels (`^name` for the inbound side); `false` leaves a relation out. */
  labels?: RelationLabels;
}>();
const primary = computed(() => props.data.entitySources?.[props.id]?.source);
const kind = computed(() => props.summary.kindOf[props.id]);
const details = computed(() => [
  { original: props.id, source: undefined, detail: props.data.entities?.[props.id] },
  ...(props.data.entityObservations?.[props.id] ?? []),
].map(entry => ({ ...entry, fields: props.part === "relations" || !entry.detail ? [] : fields(entry.detail, entry.source ?? primary.value) })));
const entityLink = (id: string) => props.summary.kindOf[id] ? hrefTo(catalogEntityPath(props.data, id)) : "";
const provenanceLinks = computed(() => new Map([...(props.data.catalog.Field ?? []), ...(props.data.catalog.PortalConnector ?? [])].map(id => {
  const source = props.data.entitySources?.[id];
  return [JSON.stringify([source?.source, source?.original ?? id]), entityLink(id)];
})));
function fields(detail: ReportEntity, source?: string) {
  const publication = source && props.data.sources?.[source];
  const key = publication && publication.repository ? publication.parent : source;
  const portal = (key && props.data.sources?.[key]?.portal) || props.data.portalName || props.data.portal;
  const reference = (id: string) => provenanceLinks.value.get(JSON.stringify([key, id]));
  const ownKinds = key && props.data.sourceKinds?.[key];
  const definition = (ownKinds || props.data.kinds)?.[kind.value];
  const declared = definition?.fields;
  const featured = new Map(definition?.display?.facts?.flatMap(hint => typeof hint === "string" ? [] : [[hint.field, hint] as const]));
  const namespaces = new Set(Object.keys(declared ?? {}).filter(name => name.includes(".")).map(name => name.split(".")[0]));
  const entries = Object.entries(detail.fields).flatMap(([name, value]): [string, unknown][] =>
    namespaces.has(name) && value && typeof value === "object" && !Array.isArray(value) && !isRedacted(value)
      ? Object.entries(value).map(([key, part]) => [name + "." + key, part])
      : [[name, value]]);
  return entries.map(([name, value]) => {
    const meta = declared?.[name];
    const hint = featured.get(name);
    const field = { field: name, label: hint?.label || fieldLabel(name), type: meta?.values?.length ? "enum" : meta?.type ?? typeof value,
      description: meta?.description || undefined, unit: hint?.unit ?? undefined };
    const wide = Array.isArray(value) ? value.length > 5 || value.some(item => item && typeof item === "object")
      : Boolean(value && typeof value === "object" && !isRedacted(value)) || typeof value === "string" && value.length > 90;
    const trace = fieldTrace(props.data, detail, field, value, declared, source);
    if (trace?.definition) {
      trace.definition.href = reference(`field:${portal}/${kind.value}.${name}`);
      trace.definition.linkLabel = "View field definition";
    }
    const connector = detail.provenance?.[name];
    if (trace && connector?.startsWith("connector:") && trace.sources[0]) {
      trace.sources[0].href = reference(`connector:${portal}/${connector.slice("connector:".length)}`);
      trace.sources[0].linkLabel = "View connector";
    }
    return { ...field, value, wide, trace };
  });
}
function edges(detail: ReportEntity): RelationEdge[] {
  const target = (id: string) => ({ id, label: props.data.entitySources?.[id]?.original ?? id, href: entityLink(id) || undefined });
  return labelEdges([
    ...(detail.relations?.in ?? []).map(edge => ({ direction: "incoming" as const, relation: edge.relation, ...target(edge.from) })),
    ...(detail.relations?.out ?? []).map(edge => ({ direction: "outgoing" as const, relation: edge.relation, ...target(edge.to) })),
  ], props.labels);
}
</script>

<template>
  <div v-for="{ detail, original, source, fields: entries } in details" :key="source ?? original" class="report-entity-details">
    <SectionCard v-if="part !== 'relations' && (entries.length || source)" :heading="heading"
      :title="source ? 'Fields from ' + data.sources?.[source]?.title : details.length > 1 ? 'Inventory fields' : 'Fields'">
      <p v-if="source" class="sub">{{ sourceLabel(data, source) }} · <code>{{ original }}</code></p>
      <p v-else-if="details.length > 1" class="sub">{{ sourceLabel(data, primary) }}</p>
      <dl class="catalog-fields">
        <div v-for="entry in entries" :key="entry.field" class="catalog-field" :class="{ wide: entry.wide }">
          <dt :data-field="entry.field">{{ entry.label }}
            <FieldDescription v-if="entry.description" :label="entry.label" :text="entry.description" />
          </dt>
          <dd :data-source="detail?.provenance?.[entry.field]">
            <div class="catalog-field-value"><CatalogField :entity-id="id" :kind="kind" :field="entry.field"
              :value="entry.value" :entity-href="entityLink" :display="entry" /></div>
            <Provenance v-if="entry.trace" :label="entry.label" :trace="entry.trace" />
          </dd>
        </div>
      </dl>
    </SectionCard>
    <SectionCard v-if="part !== 'fields' && detail && edges(detail).length" title="Related entities" :heading="heading">
      <RelationGraph :subject="source ? original : undefined" :edges="edges(detail)" />
    </SectionCard>
  </div>
</template>

<style scoped>
.report-entity-details { container-type:inline-size; }
.catalog-fields { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:0 18px; margin:10px 0 0; }
.catalog-field { position:relative; display:grid; grid-template-columns:minmax(0,1fr) minmax(0,1fr); align-items:start;
  gap:5px 9px; padding:6px 0; border-top:1px solid var(--color-line); min-width:0; }
.catalog-field dt { color:var(--color-muted); font-weight:var(--font-weight-medium); }
.catalog-field dd { display:flex; align-items:start; justify-content:flex-end; gap:5px; min-width:0; margin:0; }
.catalog-field-value { min-width:0; max-width:100%; overflow:auto; padding:3px 0; }
.catalog-field.wide { grid-column:1 / -1; grid-template-columns:minmax(0,1fr); }
.catalog-field.wide dd { justify-content:space-between; }
@container (max-width:40rem) { .catalog-fields { grid-template-columns:minmax(0,1fr); } }
</style>
