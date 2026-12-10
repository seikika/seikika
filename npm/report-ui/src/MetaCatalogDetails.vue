<script setup lang="ts">
import { entityMapHref } from "./lib/entity-connections";
import { hrefTo } from "./lib/nav";
import { computed } from "vue";
import { entityOverview } from "@seikika/ui/entity";
import EntityPage from "@seikika/ui/components/EntityPage.vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { kindRole, modelPart, roleForEntity, scorecardRole, type StandardRole } from "@seikika/ui/standard-role";
import CatalogEntityContext from "./CatalogEntityContext.vue";
import CatalogEntityFacts from "./CatalogEntityFacts.vue";
import { entitySource } from "./lib/federation";
import { kindTitle } from "./lib/kind-title";
import { title } from "./lib/rings";
import { catalogEntityPath, kindList, kindListPath } from "./lib/routes";
import { hasBothRoles, listedSide } from "./lib/roles";
import type { Summary } from "./lib/summary";
import type { CatalogReport } from "./types";
import EntityLevel from "./views/EntityLevel.vue";
import EntityScores from "./views/EntityScores.vue";

const props = defineProps<{ data: CatalogReport; summary: Summary; id: string; scope?: string; showScores?: boolean }>();
const kind = computed(() => props.summary.kindOf[props.id]);
const overview = computed(() => entityOverview(props.id, kind.value, {
  ...props.data.entities?.[props.id]?.fields, ...props.data.entityOverview?.[props.id],
}));
const owner = computed(() => overview.value.owner);
const original = computed(() => props.data.entitySources?.[props.id]?.original ?? props.id);
const scores = computed(() => Object.keys(props.data.scorecards).filter(name => props.data.scores[name]?.[props.id]));
const facts = computed(() => props.data.entities?.[props.id]);
const hasFields = computed(() => Boolean(facts.value && Object.keys(facts.value.fields).length));
const hasRelations = computed(() => Boolean(facts.value?.relations?.in.length || facts.value?.relations?.out.length));
const offers = computed(() => props.data.actions?.some(action => action.entities.includes(props.id)));
function roleOf(name: string): StandardRole | null {
  return scorecardRole(props.data.scorecards[name]);
}
const entityRole = computed(() => ["scorecard", "rule"].includes(modelPart(kind.value, props.data.kinds) ?? "") ? roleForEntity(props.data, props.id) : null);
const metaScores = computed(() => scores.value.some(name => roleOf(name) === "meta"));
const metaKind = (kind: string) => hasBothRoles(props.data) && kindRole(kind, props.data.kinds) === "meta";
// Tracks, campaigns, rubrics and assessments have their own lists, split by the item's own side.
const browse = computed(() => {
  const k = kind.value;
  const list = kindList(k, props.data.kinds);
  if (list) {
    const meta = listedSide(props.data, props.id) === "meta";
    return { href: hrefTo(kindListPath(k, meta ? "meta" : undefined, props.data.kinds)), label: "All " + (meta ? "meta-standard " : "") + list };
  }
  return { href: hrefTo(kindListPath(k, metaKind(k) ? "meta" : undefined, props.data.kinds)), label: "Browse " + kindTitle(props.data, k) + " in the " + (metaKind(k) ? "meta-catalog" : "catalog") };
});
</script>

<template>
  <div class="report-entity-details report-catalog-details">
    <SectionCard title="Catalog details">
      <EntityPage :entity="overview" :owner-href="owner && summary.kindOf[owner] ? hrefTo(catalogEntityPath(data, owner)) : undefined">
        <template #header>
          <a :href="browse.href">{{ browse.label }}</a>
          <p><a :href="entityMapHref(id, scope)">View connections</a></p>
          <p><code>{{ original }}</code>
            <span v-if="facts && data.snapshot != null" class="sub asof"> · as of snapshot <code>{{ data.snapshot }}</code></span>
          </p>
          <p v-if="entitySource(data, id)" class="sub">{{ entitySource(data, id) }}</p>
          <p v-if="overview.description">{{ overview.description }}</p>
          <p v-if="entityRole === 'meta'">This is a meta-standard. Gold means it is well-formed, not that the work has passed.</p>
          <p v-else-if="entityRole === 'standard'">This is a standard. A medal on this page from another scorecard is about this standard, not about the work it rates.</p>
          <RoleMark v-if="entityRole" :role="entityRole" />
        </template>
      </EntityPage>
      <a v-if="offers" :href="hrefTo('actions?entity=' + encodeURIComponent(id))">Preview actions for this entity</a>
    </SectionCard>
    <slot v-if="facts" name="entity-tools" :id="id" :source="data.entitySources?.[id]?.source" :snapshot="data.snapshot" />
    <CatalogEntityContext :id="id" :data="data" />
    <SectionCard v-if="showScores && scores.length" class="report-catalog-scores"
      :title="kind === 'Scorecard' ? 'How this scorecard is evaluated' : 'Catalog scorecards'">
      <p v-if="metaScores" class="sub">These results are meta-standards. Gold means this standard is well-formed, not that the work it rates has passed.</p>
      <ul>
        <li v-for="name in scores" :key="name">
          <RoleMark v-if="roleOf(name)" :role="roleOf(name) || 'standard'" />
          <a :href="hrefTo((data.comparisons?.[name] ? 'compare/' : 'scorecard/') + encodeURIComponent(name))">{{ title(data, name) }}</a>
        </li>
      </ul>
      <details :key="id" class="report-catalog-disclosure">
        <summary>Show rule results</summary>
        <section><EntityLevel :data="data" :summary="summary" :id="id" /><EntityScores :data="data" :summary="summary" :id="id" /></section>
      </details>
    </SectionCard>
    <details v-if="hasFields || hasRelations" :key="id" class="seikika-section report-catalog-disclosure">
      <summary>{{ hasFields && hasRelations ? 'Catalog fields and relationships' : hasFields ? 'Catalog fields' : 'Catalog relationships' }}</summary>
      <CatalogEntityFacts :data="data" :summary="summary" :id="id" />
    </details>
  </div>
</template>
