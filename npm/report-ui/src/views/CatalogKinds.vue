<script setup lang="ts">
/**
 * The kinds on one side of the catalog, by group, as cards or a grid: what each is, how many entities
 * it has and their weakest levels. Kinds no scorecard rates come after the rated ones in each group,
 * quieter; kinds with no entities fold into one line at the end (`catalog`, `catalog?role=meta`).
 */
import { computed } from "vue";
import CollectionView from "@seikika/ui/components/CollectionView.vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import LevelBar from "../components/LevelBar.vue";
import RichText from "../components/RichText.vue";
import { kindParts } from "../lib/bars";
import { kindDescription, kindTitle, scorecardSplit, type kindGroupsOf } from "../lib/kinds";
import { fill, ownLevel } from "../lib/levels";
import { useListLayout, useListQuery } from "../lib/list-layout";
import { matches } from "../lib/list-filter";
import { hrefTo } from "../lib/nav";
import { kindListPath, type Route } from "../lib/routes";
import { idsOnSide } from "../lib/roles";
import { LADDER } from "../lib/rules";
import type { Summary } from "../lib/summary";
import { firstSentence, fmt, plural, unscoredSentence } from "../lib/words";
import type { CatalogReport } from "../types";

type Group = ReturnType<typeof kindGroupsOf>[number];
const props = defineProps<{
  data: CatalogReport; summary: Summary; route: Route; groups: Group[];
  scored: Record<string, boolean>; compared: Record<string, boolean>;
  /** `meta` for the meta catalog, `standard` for the work's catalog, unset when the report has one catalog. */
  side?: "standard" | "meta";
  /** Kinds on the other side, for the link across. */
  other: number;
}>();
const D = computed(() => props.data);
const meta = computed(() => props.side === "meta");
const states = computed(() => [...props.summary.worstState.values()]);
const LEGEND = ["none", "bronze", "silver", "gold", "unscored"];
const layout = useListLayout(() => props.route, () => meta.value ? "meta-kinds" : "kinds");
const query = useListQuery(() => props.route);

function tile(k: string, group: Group) {
  const ids = idsOnSide(D.value, k, props.side);
  const scored = props.scored[k];
  const unscored = scored ? ids.filter(id => !props.summary.worst[id]).length : 0;
  const description = kindDescription(D.value, k);
  const parts = scored ? kindParts(props.summary, ids) : [];
  const byLevel: Record<string, number> = {};
  for (const p of parts) if (p.level !== "unscored") byLevel[p.level] = (byLevel[p.level] || 0) + p.n;
  const weakest = Object.keys(byLevel).sort((a, b) => LADDER.indexOf(a) - LADDER.indexOf(b))[0];
  return {
    k, description, parts, scored, ids: ids.length, unscored,
    title: kindTitle(D.value, k),
    group: group.title,
    href: hrefTo(kindListPath(k, props.side, props.data.kinds)),
    quiet: !scored && !props.compared[k],
    count: plural(ids.length, "entity", "entities") + scorecardSplit(D.value, k) + (scored ? (unscored ? " · " + fmt(unscored) + " not scored" : "") : props.compared[k] ? " · compared" : " · not scored"),
    why: unscored * 10 > ids.length ? unscoredSentence(description) : null,
    mix: Object.keys(byLevel).map(l => fmt(byLevel[l]) + " " + ownLevel(D.value, k, l)),
    weakest: weakest ?? "",
    weakestSort: weakest ? LADDER.indexOf(weakest) : 99,
  };
}
type Tile = ReturnType<typeof tile>;
const view = computed(() => {
  const all: Tile[] = [];
  const empty: Tile[] = [];
  const groups = props.groups.map(g => {
    const tiles = g.kinds.map(k => tile(k, g)).filter(t => matches(query.value, t.title, t.k, t.description, g.title));
    for (const t of tiles) (t.ids ? all : empty).push(t);
    // Rated kinds first, in the group's declared order; kinds no scorecard rates after them.
    const live = tiles.filter(t => t.ids);
    return { ...g, tiles: [...live.filter(t => !t.quiet), ...live.filter(t => t.quiet)] };
  }).filter(g => g.tiles.length);
  const total = props.groups.reduce((n, g) => n + g.kinds.length, 0);
  const entities = props.groups.reduce((n, g) => n + (g.count || 0), 0);
  return { groups, all, empty, total, entities, shown: all.length + empty.length };
});
const groupSub = (g: { count?: number; kinds: string[] }) => plural(g.count, "entity", "entities")
  + (g.kinds.length > 1 ? ": " + g.kinds.map(k => fmt(idsOnSide(D.value, k, props.side).length) + " " + kindTitle(D.value, k)).join(" · ") : "");

const COLUMNS: DataGridColumn<Tile>[] = [
  { id: "kind", header: "Kind", value: t => t.title, href: t => t.href, context: t => t.description ? firstSentence(t.description).replace(/`/g, "") : undefined, groupable: false, size: 300 },
  { id: "group", header: "Group", value: t => t.group, aggregate: "count", size: 180 },
  { id: "entities", header: "Entities", value: t => t.ids, groupable: false, size: 100 },
  { id: "weakest", header: "Lowest level", value: t => t.weakest, presentation: "level", sortValue: t => t.weakestSort, size: 140 },
  { id: "mix", header: "Each entity at its weakest level", value: t => t.scored ? t.mix.join(" · ") : "not scored", groupable: false, size: 260 },
  { id: "unscored", header: "Not scored", value: t => t.scored ? t.unscored : t.ids, groupable: false, size: 110 },
];
</script>

<template>
  <section :class="{ 'meta-catalog': meta }">
    <div class="head"><h2>{{ meta ? "Meta-catalog" : "Catalog" }}</h2><span class="sub">{{ fmt(view.entities) + " entities in " + view.total + " kinds and " + plural(groups.length, "group") }}</span></div>
    <p class="lede">{{ data.publicCatalog ? "Browse the repositories published by this portal." : meta ? "The portal's own model: its scorecards and rules, the kinds and fields they read, the rubrics and assessments behind judged rules, and the tracks and campaigns that organize the work. Meta-standards rate these." : data.sources ? "Browse entities from the local portal and federated repositories by kind." : "Everything the portal derived from this repository, grouped by what it is about. The bar under a kind shows each entity's lowest level across the scorecards that rate it; pick a kind to list its entities." }}<template v-if="side && other">{{ " " }}<a :href="hrefTo(meta ? 'catalog' : 'catalog?role=meta')">{{ meta ? "The work's kinds →" : plural(other, "kind") + " of the portal's own model are in the meta-catalog →" }}</a></template></p>
    <div v-if="!data.publicCatalog" class="legend" style="margin:0 0 12px">
      <span v-for="l in LEGEND" :key="l"><span v-if="l === 'unscored'" class="dot unscored"></span><span v-else class="dot" :style="'background:' + fill(l)"></span>{{ l === "unscored" ? "not scored: out of every scorecard's scope, or none has run on it" : l }}</span>
      <span v-if="states.includes('hollow')"><span class="dot hatch" :style="'--seg:' + fill('bronze')"></span>hatched: not assessed by an agent yet</span>
      <span v-if="states.includes('unrun')"><span class="dot dots" :style="'--seg:' + fill('silver')"></span>◌ dotted: provisional, checks not run in this build</span>
    </div>
    <CollectionView v-model:layout="layout" v-model:query="query" noun="kinds" :shown="view.shown" :total="view.total" search-label="Search kinds">
      <template #cards>
        <div v-for="g in view.groups" :key="g.name" class="kgroup">
          <div class="kgh"><h3>{{ g.title }}</h3><span class="sub">{{ groupSub(g) }}</span></div>
          <p v-if="g.description" class="sub kgd">{{ g.description }}</p>
          <div class="kinds">
            <a v-for="t in g.tiles" :key="t.k" :href="t.href" :class="['kind', { quiet: t.quiet, 'sk-meta-surface': meta }]" :title="t.description ? t.description.replace(/`/g, '') : undefined">
              <strong>{{ t.title }}</strong>
              <small v-if="t.description"><RichText :text="firstSentence(t.description)" /></small>
              <span>{{ t.count }}</span>
              <small v-if="t.why" class="kwhy"><RichText :text="t.why" /></small>
              <template v-if="t.scored">
                <LevelBar v-if="t.parts.length" :parts="t.parts" cls="xs" />
                <small v-if="t.mix.length" class="kmix" title="Each entity counted at its weakest level">{{ t.mix.join(" · ") }}</small>
              </template>
            </a>
          </div>
        </div>
      </template>
      <template #grid>
        <DataGrid :columns="COLUMNS" :rows="view.all" :row-key="t => t.k" :caption="plural(view.all.length, 'kind')" leaf-noun="kinds" height="none" :initial-sort="[{ id: 'weakest' }]" />
      </template>
    </CollectionView>
    <p v-if="view.empty.length" class="sub kempty">{{ plural(view.empty.length, "kind has", "kinds have") + " no entities in this snapshot: " }}<template v-for="(t, i) in view.empty" :key="t.k">{{ i ? ", " : "" }}<a :href="t.href">{{ t.title }}</a></template>.</p>
  </section>
</template>
