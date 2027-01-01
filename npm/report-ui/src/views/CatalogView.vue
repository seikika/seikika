<script setup lang="ts">
/**
 * Browse the types in a portal and discover which records it contains.
 * @pageId catalog
 * @entry
 * @audience contributor
 * @task browse-kinds
 * @alternative overview.guide - The guide supports reading by topic.
 */
/**
 * Filter the records of one type and open the relevant item.
 * @pageId catalog.detail
 * @audience maintainer
 * @task compare-records
 * @alternative catalog - The index offers type selection across the whole inventory.
 */
/**
 * The catalog: every kind by group, or one kind's entities with a level per scorecard that rates it.
 * `catalogIds`, from a CEL filter, narrows the list to the entities it matched.
 */
import UnitFileNote from "./UnitFileNote.vue";
import VerificationSummary from "./VerificationSummary.vue";
import { decisionFor } from "../lib/verification";
import { hrefTo, go, liveQuery, replaceRoute } from "../lib/nav";
import { computed, ref, watch } from "vue";
import { modelPart, roleForEntity } from "@seikika/ui/standard-role";
import { targetKinds } from "../lib/scorecard-target";
import { countsFor, listSide, setAsideFor } from "../lib/roles";
import { catalogSide, modelTitle, splitCatalog, useWorkspace } from "../lib/workspace";
import { useCatalogSide } from "../lib/catalog-sides";
import LevelBar from "../components/LevelBar.vue";
import PartsLegend from "../components/PartsLegend.vue";
import RichText from "../components/RichText.vue";
import ReservedKindNote from "../components/ReservedKindNote.vue";
import RoleNote from "../components/RoleNote.vue";
import { kindParts } from "../lib/bars";
import { enc } from "../lib/href";
import { kindCount, kindDescription, kindTitle, scorecardSplit } from "../lib/kinds";
import { ownLevel } from "../lib/levels";
import { kindListPath, type Route } from "../lib/routes";
import type { Part } from "../lib/bars";
import { levelPath, segmentEvidence } from "../lib/level-filter";
import type { Summary } from "../lib/summary";
import { andList, fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";
import NamedCollectionView from "./NamedCollectionView.vue";
import CatalogKindCollection from "./CatalogKindCollection.vue";
import CatalogKinds from "./CatalogKinds.vue";
import CatalogScopeNote from "./CatalogScopeNote.vue";
import SchemaMap from "./SchemaMap.vue";

const props = defineProps<{ data: CatalogReport; summary: Summary; route: Route; catalogIds?: ReadonlySet<string> }>();
const workspace = useWorkspace();
const compact = typeof matchMedia === "function" && matchMedia("(max-width: 600px)").matches;
const D = computed(() => props.data);
const catalog = computed(() => D.value.catalog || {});
const collectionName = computed(() => !props.route.kind && props.route.query?.collection || undefined);
const collection = computed(() => props.data.collections?.find(view => view.name === collectionName.value));
const selected = computed(() => props.route.kind && catalog.value[props.route.kind] ? props.route.kind : null);
// A kind the report declares but holds no entity of, such as a reserved kind not used yet.
const unused = computed(() => !selected.value && props.route.kind && D.value.kinds?.[props.route.kind] ? props.route.kind : null);
// With meta-standards, the catalog has two sides: the work's kinds, and the portal's own model (`?role=meta`).
// A kind's page sits on its kind's side, so every entity has one home.
const side = computed(() => splitCatalog(D.value, workspace())
  ? (selected.value || unused.value ? catalogSide((selected.value || unused.value)!, D.value.kinds, workspace()) : listSide(props.route)) : undefined);
const setAside = computed(() => side.value && selected.value ? setAsideFor(D.value, selected.value) : []);
const { groups, kindTotal, sideKinds, sideEntities, scored, compared } = useCatalogSide(() => D.value, () => side.value);
// Each segment and count of the kind's bar opens the list at that level, keeping the rest of the address.
function levelHref(level: string, part: Part) {
  const params = new URLSearchParams(Object.entries(props.route.query ?? {}).filter((entry): entry is [string, string] => typeof entry[1] === "string"));
  params.delete("level");
  const path = levelPath("catalog/" + enc(selected.value!) + (params.size ? "?" + params : ""), level, segmentEvidence(kind.value.levels, part));
  return path.includes("level=") ? hrefTo(path) : undefined;
}
const collectionHref = (name: string) => hrefTo("catalog?" + new URLSearchParams({ collection: name }));
const catalogHome = computed(() => side.value === "meta" ? "catalog?role=meta" : "catalog");
const schemaHref = computed(() => {
  const params = new URLSearchParams({ view: "map" });
  if (props.route.kind) params.set("focus", props.route.kind);
  if (props.route.query?.scope) params.set("scope", props.route.query.scope);
  return hrefTo("catalog?" + params);
});

const q = ref("");
const collectionKey = computed(() => JSON.stringify([selected.value, props.route.query?.scope, props.route.query?.group]));
// Keep the collection mounted while its snapshot and matching rows are refreshed.
watch([collectionKey, () => props.route.query?.q], ([, query]) => {
  q.value = query ?? "";
}, { immediate: true });

function search(value: string) {
  q.value = value;
  // Keep the rest of the address as it is now (the layout, a CEL filter, a level) and change only the search.
  const params = liveQuery();
  if (q.value) params.set("q", q.value);
  else params.delete("q");
  replaceRoute("catalog/" + enc(selected.value!) + (params.size ? "?" + params : ""));
}
function pickKind(event: Event) {
  go("catalog/" + enc((event.target as HTMLSelectElement).value));
}

// With a kind open, the kind grid folds to one chip row per group so the list starts near the top.
const kind = computed(() => {
  const k = selected.value!;
  const ids = catalog.value[k] || [];
  // A kind declared in two groups belongs to the later one.
  const group = groups.value.filter(g => g.kinds.includes(k)).pop();
  const named = group && group.name ? group.title : "";
  const nScored = ids.filter(id => props.summary.worst[id]).length;
  const partial = scored.value[k] && nScored < ids.length;
  return {
    decisions: ids.length > 0 && ids.every(id => decisionFor(D.value, id)),
    title: kindTitle(D.value, k),
    combinesLevels: Object.entries(D.value.scorecards || {}).filter(([name, card]) =>
      targetKinds(card).includes(k) && !D.value.comparisons?.[name] && countsFor(D.value, k, name)).length > 1,
    singular: kindCount(D.value, k, 1).replace(/^1 /, ""),
    description: kindDescription(D.value, k),
    crumb: " / " + (named ? named + " / " : "") + kindTitle(D.value, k),
    count: (named ? named + " · " : "") + plural(ids.length, "entity", "entities") + scorecardSplit(D.value, k) + (partial ? " · " + fmt(nScored) + " scored · " + fmt(ids.length - nScored) + " not scored" : ""),
    unscored: partial ? ids.length - nScored : 0,
    roles: ["scorecard", "rule"].includes(modelPart(k, D.value.kinds) ?? "") ? ids.map(id => roleForEntity(D.value, id)) : null,
    levels: (scored.value[k] ? kindParts(props.summary, ids) : []).map(p => ({ ...p, label: ownLevel(D.value, k, p.level) })),
  };
});
</script>

<template>
  <SchemaMap v-if="route.query?.view === 'map'" :data="data" :route="route" />
  <NamedCollectionView v-else-if="collection" :key="collection.name" :data="data" :route="route" :collection="collection" />
  <section v-else-if="collectionName"><nav class="crumb" aria-label="Breadcrumb"><a :href="hrefTo('catalog')">Catalog</a></nav>
    <h2>Collection unavailable</h2><p class="empty">This snapshot has no collection named “{{ collectionName }}”.</p>
  </section>
  <template v-else>
  <p v-if="!workspace() || side === 'meta'" class="catalog-schema-link"><a :href="schemaHref">Schema map</a></p>
  <nav v-if="!selected && !unused && data.collections?.length" class="catalog-collections" aria-label="Collections">
    <h2>Collections</h2><ul>
      <li v-for="view in data.collections" :key="view.name"><a :href="collectionHref(view.name)">{{ view.title }}</a></li>
    </ul>
  </nav>
  <section v-if="!kindTotal"><div class="empty">Catalog is empty in this report.</div></section>
  <section v-else-if="unused" id="kind-list" data-focus="">
    <nav class="crumb" aria-label="Breadcrumb"><a :href="hrefTo(catalogHome)">{{ side === "meta" ? modelTitle(workspace()) : "Catalog" }}</a></nav>
    <div class="head"><div><h2 tabindex="-1">{{ kindTitle(data, unused) }}</h2><code v-if="kindTitle(data, unused) !== unused" class="kid">{{ unused }}</code></div><span class="sub">0 entities</span></div>
    <p v-if="kindDescription(data, unused)" class="lede"><RichText :text="kindDescription(data, unused)" /></p>
    <p class="empty">No {{ kindTitle(data, unused) }} entity is in this report yet. The kind is declared, so the list fills once a source sends one.</p>
    <ReservedKindNote :data="data" :kind="unused" open />
  </section>
  <CatalogKinds v-else-if="!selected" :key="side ?? 'all'" :data="data" :summary="summary" :route="route" :groups="groups" :side="side" :other="kindTotal - sideKinds" :scored="scored" :compared="compared" />
  <div v-else :key="collectionKey">
    <section class="kchips-wrap">
      <div class="head"><h2>{{ side === "meta" ? modelTitle(workspace()) : "Catalog" }}</h2><span class="sub">{{ fmt(side ? sideEntities : summary.entityCount) + " entities in " + sideKinds + " kinds · " }}<a :href="hrefTo(catalogHome)">all kinds, with descriptions</a></span></div>
      <div v-for="g in groups" :key="g.name" class="kchips">
        <span class="kchips-g">{{ g.title }}</span>
        <div class="box"><a v-for="k in g.kinds" :key="k" :href="hrefTo(kindListPath(k, side, data.kinds))" :aria-current="k === selected ? 'true' : undefined">{{ kindTitle(data, k) }}<b>{{ fmt((catalog[k] || []).length) }}</b></a></div>
      </div>
    </section>
    <section id="kind-list" data-focus="">
      <label class="picker"><span class="sub">Kind</span><select :value="selected" aria-label="Kind" @change="pickKind">
        <optgroup v-for="g in groups" :key="g.name" :label="g.title">
          <option v-for="k in g.kinds" :key="k" :value="k">{{ kindTitle(data, k) + " (" + fmt((catalog[k] || []).length) + ")" }}</option>
        </optgroup>
      </select></label>
      <nav class="crumb" aria-label="Breadcrumb"><a :href="hrefTo(catalogHome)">{{ side === "meta" ? modelTitle(workspace()) : "Catalog" }}</a>{{ kind.crumb }}</nav>
      <div class="head">
        <div><h2 tabindex="-1">{{ kind.title }}</h2><code v-if="kind.title !== selected" class="kid">{{ selected }}</code></div>
        <span v-if="!kind.decisions" class="sub">{{ kind.count }}</span>
      </div>
      <p v-if="!kind.decisions && kind.levels.length && kind.combinesLevels" class="sub level-summary">Each {{ kind.singular }} counts once at its lowest level across applicable scorecards.</p>
      <component :is="compact && !kind.decisions ? 'details' : 'div'">
      <summary v-if="compact && !kind.decisions">About this kind and its levels</summary>
      <p v-if="kind.description" class="lede"><RichText :text="kind.description" /></p>
      <ReservedKindNote :data="data" :kind="selected" />
      <UnitFileNote v-if="selected === 'Unit'" :data="data" />
      <RoleNote v-if="kind.roles" :roles="kind.roles" />
      <VerificationSummary v-if="kind.decisions" :kind="selected" :data="data" />
      <template v-else>
      <CatalogScopeNote v-if="kind.unscored" :data="data" :kind="selected" :n="kind.unscored" />
      <div v-if="kind.levels.length">
        <LevelBar :parts="kind.levels" :href-for="levelHref" />
        <PartsLegend :parts="kind.levels" :href-for="levelHref" />
      </div>
      <p v-else-if="compared[selected]" class="sub">{{ "Compared rather than levelled: " }}<a :href="hrefTo('compare')">see how they stand →</a></p>
      <p v-else-if="!workspace()" class="sub">No scorecard rates this kind.</p>
      </template>
      </component>
      <p v-if="side && setAside.length" class="sub set-aside">{{ "Levels here count the " + (side === "meta" ? "meta-standards" : "standards") + " only. Also rating this kind, on the " + (side === "meta" ? "standards'" : "meta-standards'") + " side: " + andList(setAside) + "." }}</p>
      <p v-if="selected === 'Action' && data.kinds?.Action?.reserved && !data.publicCatalog" class="lede">
        These are definitions. “Verification configured” means a check is planned. Open a run to see what actually happened.
        <span v-if="!data.actions?.length">This report offers no requests.</span>
        <br /><a :href="hrefTo('actions')">Check availability and next steps →</a>
      </p>
      <CatalogKindCollection :data="data" :kind="selected" :route="route" :q="q" :catalog-ids="catalogIds" :worst="summary.worst" :worst-state="summary.worstState" @search="search" />
    </section>
  </div>
  </template>
</template>


<style scoped>
.catalog-collections ul { display: flex; flex-wrap: wrap; gap: .6rem 1.4rem; list-style: none; padding: 0; }
</style>
