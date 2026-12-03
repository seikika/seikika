<script setup lang="ts">
/**
 * The catalog: every kind by group, or one kind's entities with a level per scorecard that rates it.
 * `catalogIds`, from a CEL filter, narrows the list to the entities it matched.
 */
import { hrefTo, go, replaceRoute } from "../lib/nav";
import { computed, ref, watch } from "vue";
import { kindRole, roleForEntity } from "@seikika/ui/standard-role";
import { hasBothRoles, idsOnSide, listSide, sideOf } from "../lib/roles";
import LevelBar from "../components/LevelBar.vue";
import PartsLegend from "../components/PartsLegend.vue";
import RichText from "../components/RichText.vue";
import RoleNote from "../components/RoleNote.vue";
import { kindParts } from "../lib/bars";
import { enc } from "../lib/href";
import { kindDescription, kindGroupsOf, kindTitle, scorecardSplit } from "../lib/kinds";
import { ownLevel } from "../lib/levels";
import { kindListPath, type Route } from "../lib/routes";
import { scoredKinds, type Summary } from "../lib/summary";
import { fmt, plural } from "../lib/words";
import type { CatalogReport } from "../types";
import CatalogEntityList from "./CatalogEntityList.vue";
import CatalogFederatedList from "./CatalogFederatedList.vue";
import CatalogKinds from "./CatalogKinds.vue";
import CatalogScopeNote from "./CatalogScopeNote.vue";

const props = defineProps<{ data: CatalogReport; summary: Summary; route: Route; catalogIds?: ReadonlySet<string> }>();
const D = computed(() => props.data);
const catalog = computed(() => D.value.catalog || {});
const allGroups = computed(() => kindGroupsOf(D.value));
const selected = computed(() => props.route.kind && catalog.value[props.route.kind] ? props.route.kind : null);
// With meta-standards, the catalog has two sides: the work's kinds, and the portal's own model (`?role=meta`).
// A kind's page sits on its kind's side, so every entity has one home.
const side = computed(() => !D.value.publicCatalog && hasBothRoles(D.value)
  ? (selected.value ? sideOf(kindRole(selected.value)) : listSide(props.route)) : undefined);
const onSide = (k: string) => !side.value || sideOf(kindRole(k)) === side.value;
const groups = computed(() => allGroups.value.map(g => {
  const kinds = g.kinds.filter(onSide);
  return { ...g, kinds, count: kinds.reduce((n, k) => n + idsOnSide(D.value, k, side.value).length, 0) };
}).filter(g => g.kinds.length));
const kindTotal = computed(() => allGroups.value.reduce((n, g) => n + g.kinds.length, 0));
const sideKinds = computed(() => groups.value.reduce((n, g) => n + g.kinds.length, 0));
const sideEntities = computed(() => groups.value.reduce((n, g) => n + (g.count || 0), 0));
const catalogHome = computed(() => side.value === "meta" ? "catalog?role=meta" : "catalog");
const scored = computed<Record<string, boolean>>(() => scoredKinds(D.value));
const compared = computed(() => {
  const out: Record<string, boolean> = {};
  for (const n of Object.keys(D.value.comparisons || {})) {
    const k = ((D.value.scorecards || {})[n] || {}).kind;
    if (k) out[k] = true;
  }
  return out;
});

const q = ref("");
// A new address or new data draws the page afresh, as a new page: the name filter from the address,
// the first page of rows, every group folded and nothing focused.
const generation = ref(0);
watch(() => [props.route, props.data, props.catalogIds], () => {
  q.value = props.route.query?.q || "";
  generation.value++;
}, { immediate: true });

function search(value: string) {
  q.value = value;
  const params = new URLSearchParams();
  if (q.value) params.set("q", q.value);
  if (props.route.query?.filter) params.set("filter", props.route.query.filter);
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
    title: kindTitle(D.value, k),
    description: kindDescription(D.value, k),
    crumb: " / " + (named ? named + " / " : "") + kindTitle(D.value, k),
    count: (named ? named + " · " : "") + plural(ids.length, "entity", "entities") + scorecardSplit(D.value, k) + (partial ? " · " + fmt(nScored) + " scored · " + fmt(ids.length - nScored) + " not scored" : ""),
    unscored: partial ? ids.length - nScored : 0,
    roles: k === "Scorecard" || k === "Rule" ? ids.map(id => roleForEntity(D.value, id)) : null,
    levels: (scored.value[k] ? kindParts(props.summary, ids) : []).map(p => ({ ...p, label: ownLevel(D.value, k, p.level) })),
  };
});
</script>

<template>
  <section v-if="!kindTotal" :key="'e' + generation"><div class="empty">Catalog is empty in this report.</div></section>
  <CatalogFederatedList v-else-if="selected && data.sources" :key="'f' + generation" :data="data" :kind="selected" :query="route.query || {}" :catalog-ids="catalogIds" />
  <CatalogKinds v-else-if="!selected" :key="'k' + generation" :data="data" :summary="summary" :route="route" :groups="groups" :side="side" :other="kindTotal - sideKinds" :scored="scored" :compared="compared" />
  <div v-else :key="'s' + generation">
    <section class="kchips-wrap">
      <div class="head"><h2>{{ side === "meta" ? "Meta-catalog" : "Catalog" }}</h2><span class="sub">{{ fmt(side ? sideEntities : summary.entityCount) + " entities in " + sideKinds + " kinds · " }}<a :href="hrefTo(catalogHome)">all kinds, with descriptions</a></span></div>
      <div v-for="g in groups" :key="g.name" class="kchips">
        <span class="kchips-g">{{ g.title }}</span>
        <div class="box"><a v-for="k in g.kinds" :key="k" :href="hrefTo(kindListPath(k, side))" :aria-current="k === selected ? 'true' : undefined">{{ kindTitle(data, k) }}<b>{{ fmt((catalog[k] || []).length) }}</b></a></div>
      </div>
    </section>
    <section id="kind-list" data-focus="">
      <label class="picker"><span class="sub">Kind</span><select :value="selected" aria-label="Kind" @change="pickKind">
        <optgroup v-for="g in groups" :key="g.name" :label="g.title">
          <option v-for="k in g.kinds" :key="k" :value="k">{{ kindTitle(data, k) + " (" + fmt((catalog[k] || []).length) + ")" }}</option>
        </optgroup>
      </select></label>
      <nav class="crumb" aria-label="Breadcrumb"><a :href="hrefTo(catalogHome)">{{ side === "meta" ? "Meta-catalog" : "Catalog" }}</a>{{ kind.crumb }}</nav>
      <div class="head">
        <div><h2 tabindex="-1">{{ kind.title }}</h2><code v-if="kind.title !== selected" class="kid">{{ selected }}</code></div>
        <span class="sub">{{ kind.count }}</span>
      </div>
      <p v-if="kind.description" class="lede"><RichText :text="kind.description" /></p>
      <RoleNote v-if="kind.roles" :roles="kind.roles" />
      <CatalogScopeNote v-if="kind.unscored" :data="data" :kind="selected" :n="kind.unscored" />
      <div v-if="kind.levels.length"><LevelBar :parts="kind.levels" /><PartsLegend :parts="kind.levels" /></div>
      <p v-else-if="compared[selected]" class="sub">{{ "Compared rather than levelled: " }}<a :href="hrefTo('compare')">see how they stand →</a></p>
      <p v-else class="sub">No scorecard rates this kind.</p>
      <input type="search" placeholder="Filter by name…" :aria-label="'Filter ' + kind.title + ' entities by name'" :value="q" @input="search(($event.target as HTMLInputElement).value)" />
      <CatalogEntityList :data="data" :kind="selected" :q="q" :catalog-ids="catalogIds" @clear="search('')" />
    </section>
  </div>
</template>
