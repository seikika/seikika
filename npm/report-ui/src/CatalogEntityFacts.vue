<script setup lang="ts">
import { hrefTo } from "./lib/nav";
import { computed } from "vue";
import CatalogField from "./extensions/CatalogField.vue";
import FieldDescription from "./FieldDescription.vue";
import Provenance, { type ProvenanceTrace } from "@seikika/ui/components/ValueProvenance.vue";
import RelatedEntityGrid from "./RelatedEntityGrid.vue";
import type { ReportEntity } from "./types";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import type { CatalogReport } from "./types";
import type { Summary } from "./lib/summary";
import { catalogEntityPath } from "./lib/routes";
import { sourceLabel } from "./lib/federation";
import type { RelationLabels } from "./lib/relation-labels";
import { catalogObservations, relationshipObservations, relationshipPeerName, type RelationshipObservations } from "./lib/entity-relations";
import { kindFieldLabel } from "./lib/kind-display";
import { fieldTrace, isRedacted } from "./lib/field-provenance";
import { fmt } from "./lib/words";

const props = defineProps<{
  data: CatalogReport; summary: Summary; id: string;
  /** Only the fields or only the related entities. Both when left out. */
  part?: "fields" | "relations";
  heading?: "h2" | "h3" | "h4";
  /** The kind's relation labels (`^name` for the inbound side); `false` leaves a relation out. */
  labels?: RelationLabels;
  relationships?: RelationshipObservations;
}>();
const primary = computed(() => props.data.entitySources?.[props.id]?.source);
const kind = computed(() => props.summary.kindOf[props.id]);
const compactLimit = 8;
const directions = ["incoming", "outgoing"] as const;
const details = computed(() => {
  const placeSingles = props.part === undefined || props.relationships !== undefined;
  const observations = props.relationships ?? (props.part === "fields"
    ? catalogObservations(props.data, props.id).map(entry => ({ ...entry, groups: [] }))
    : relationshipObservations(props.data, props.id, kind.value, props.labels ?? props.data.kinds?.[kind.value]?.display?.relations));
  return observations.map(entry => {
    const byField = new Map(placeSingles ? entry.groups.flatMap(group => group.field ? [[group.field, group] as const] : []) : []);
    return {
      ...entry,
      fields: props.part === "relations" || !entry.detail ? [] : fields(entry.detail, entry.source ?? primary.value).map(field => {
        const group = byField.get(field.field) ?? (field.field === "ownership" ? byField.get("ownership.owner") : undefined);
        if (!group) return { ...field, entityHref: entityLink };
        const peer = group.peers[0];
        const original = props.data.entitySources?.[peer]?.original ?? peer;
        // Field values in child reports can still use local IDs. The edge supplies the scoped peer.
        const entityHref = (id: string) => entityLink(id === original ? peer : id);
        return { ...field, entityHref, trace: field.trace ?? relationshipTrace(group.label, peer, entry.original, entry.source) };
      }),
      singles: placeSingles ? entry.groups.filter(group => group.single && !group.field).map(group => ({
        ...group, trace: relationshipTrace(group.label, group.peers[0], entry.original, entry.source),
      })) : [],
      related: directions.map(direction => ({ direction,
        groups: entry.groups.filter(group => group.direction === direction && (!placeSingles || !group.single)),
      })).filter(side => side.groups.length),
    };
  });
});
const entityLink = (id: string) => props.summary.kindOf[id] ? hrefTo(catalogEntityPath(props.data, id)) : "";
const peerName = (id: string) => relationshipPeerName(props.data, id);
// A field that names a catalog entity, such as a unit's primary language, shows its name.
const refName = (id: string) => props.summary.kindOf[id] ? peerName(id) : undefined;
function relationshipTrace(label: string, peer: string, original: string, source?: string): ProvenanceTrace {
  const publication = source ?? primary.value;
  const publisher = sourceLabel(props.data, publication) || props.data.portal;
  const canonical = props.data.entitySources?.[props.id]?.original ?? props.id;
  const peerId = props.data.entitySources?.[peer]?.original ?? peer;
  return {
    sources: [{ label: publisher, value: original }],
    operation: source && original !== canonical ? { label: "Catalog alias", value: canonical } : undefined,
    result: { label, value: peerId, href: entityLink(peer) || undefined, linkLabel: "Open entity" },
  };
}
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
    const field = { field: name, label: hint?.label || kindFieldLabel({ kinds: ownKinds || props.data.kinds }, kind.value, name), type: meta?.values?.length ? "enum" : meta?.type ?? typeof value,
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
</script>

<template>
  <div v-for="{ detail, original, source, fields: entries, singles, related } in details" :key="JSON.stringify([source, original])" class="report-entity-details">
    <SectionCard v-if="part !== 'relations' && (entries.length || singles.length || source)" :heading="heading"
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
              :value="entry.value" :entity-href="entry.entityHref" :entity-name="refName" :display="entry" /></div>
            <Provenance v-if="entry.trace" :label="entry.label" :trace="entry.trace" />
          </dd>
        </div>
        <div v-for="group in singles" :key="group.key" class="catalog-field catalog-relation-field">
          <dt>{{ group.label }}</dt>
          <dd>
            <a v-if="entityLink(group.peers[0])" :href="entityLink(group.peers[0])">{{ peerName(group.peers[0]) }}</a>
            <span v-else>{{ peerName(group.peers[0]) }}</span>
            <Provenance :label="group.label" :trace="group.trace" />
          </dd>
        </div>
      </dl>
    </SectionCard>
    <SectionCard v-if="part !== 'fields' && related.length" title="Related entities" :heading="heading">
      <p v-if="source" class="sub">{{ sourceLabel(data, source) }} · <code>{{ original }}</code></p>
      <p v-else-if="details.length > 1" class="sub">{{ sourceLabel(data, primary) }}</p>
      <section v-for="side in related" :key="side.direction" class="related-direction">
        <h5>{{ side.direction === 'incoming' ? 'Incoming' : 'Outgoing' }}</h5>
        <template v-for="group in side.groups" :key="group.key">
          <dl v-if="group.peers.length <= compactLimit" class="related-compact">
            <div class="catalog-field catalog-relation-field">
              <dt>{{ group.label }} <small v-if="!group.single" class="sub">({{ fmt(group.peers.length) }})</small></dt>
              <dd>
                <ul>
                  <li v-for="peer in group.peers" :key="peer">
                    <a v-if="entityLink(peer)" :href="entityLink(peer)">{{ peerName(peer) }}</a>
                    <span v-else>{{ peerName(peer) }}</span>
                  </li>
                </ul>
              </dd>
            </div>
          </dl>
          <div v-else class="related-collection">
            <h6>{{ group.label }} <small class="sub">{{ fmt(group.peers.length) }} linked</small></h6>
            <RelatedEntityGrid :data="data" :summary="summary" :peers="group.peers" :label="group.label" />
          </div>
        </template>
      </section>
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
.catalog-relation-field { overflow-wrap:anywhere; }
.catalog-relation-field dd { text-align:end; }
.catalog-relation-field a { display:inline-flex; align-items:center; min-block-size:24px; }
.related-direction { margin-block-start:12px; min-inline-size:0; }
.related-direction h5 { margin:0 0 5px; font-size:var(--font-size-md); }
.related-compact { margin:0; }
.related-compact ul { display:flex; flex-wrap:wrap; justify-content:flex-end; gap:4px 12px; margin:0; padding:0; list-style:none; }
.related-collection { margin-block:6px 12px; padding-block-start:6px; border-top:1px solid var(--color-line); }
.related-collection h6 { margin:0; font-size:var(--font-size-md); }
.related-collection h6 small { margin-inline-start:6px; font-weight:var(--font-weight-regular); }
@container (max-width:40rem) { .catalog-fields { grid-template-columns:minmax(0,1fr); } }
</style>
