<script setup lang="ts">
/**
 * The kinds on one side of the catalog, by group, as cards or a grid: what each is, how many entities
 * it has and their weakest levels. Kinds no scorecard rates come after the rated ones in each group,
 * quieter; kinds with no entities fold into one line at the end (`catalog`, `catalog?role=meta`).
 *
 * The cards pack into columns by height, so the whole inventory reads breadth first: each names its
 * first members with their weakest level, and the scorecards that rate it with the share at their top
 * level. A search also matches member names, and then a card lists the members it matched.
 */
import { targetKinds } from "../lib/scorecard-target";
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
import { entityLabel } from "../lib/explore";
import { enc } from "../lib/href";
import ReportSearch from "./ReportSearch.vue";
import { currentRoute, hrefTo, replaceRoute } from "../lib/nav";
import { catalogEntityPath, kindListPath, type Route } from "../lib/routes";
import { idsOnSide } from "../lib/roles";
import type { Part } from "../lib/bars";
import { levelPath, segmentEvidence } from "../lib/level-filter";
import { LADDER } from "../lib/rules";
import type { Summary } from "../lib/summary";
import { firstSentence, fmt, plural, unscoredSentence } from "../lib/words";
import type { CatalogReport } from "../types";

import { modelTitle, useReading, useWorkspace } from "../lib/workspace";

type Group = ReturnType<typeof kindGroupsOf>[number];
const props = defineProps<{
  data: CatalogReport; summary: Summary; route: Route; groups: Group[];
  scored: Record<string, boolean>; compared: Record<string, boolean>;
  /** `meta` for the meta catalog, `standard` for the work's catalog, unset when the report has one catalog. */
  side?: "standard" | "meta";
  /** Kinds on the other side, for the link across. */
  other: number;
  /** Title of the section, when it is not the catalog page's own. */
  heading?: string;
  preview?: boolean;
}>();
const D = computed(() => props.data);
const meta = computed(() => props.side === "meta");
const workspace = useWorkspace();
const reading = useReading();
/** Levels mean nothing where no scorecard rates anything. */
const anyScored = computed(() => Object.values(props.scored).some(Boolean));
const states = computed(() => [...props.summary.worstState.values()]);
const LEGEND = ["none", "bronze", "silver", "gold", "unscored"];
const layout = useListLayout(() => props.route, () => meta.value ? "meta-kinds" : "kinds");
const query = useListQuery(() => props.route);
function changed(value: string) {
  query.value = value;
  // The address keeps the search, so going back from an entity finds it as it was.
  const [path, held] = currentRoute().slice(1).split("?", 2);
  const params = new URLSearchParams(held);
  if (value) params.set("q", value);
  else params.delete("q");
  replaceRoute((path || "overview") + (params.size ? "?" + params : ""));
}
const catalogLink = computed(() => hrefTo("catalog" + (query.value ? "?q=" + enc(query.value) : "")));

// How many members a card names: every one of a small kind, then a few more as the kind grows.
function named(n: number) {
  if (props.preview) return Math.min(3,n);
  if (n <= 10) return n;
  if (n < 40) return 6;
  return n < 150 ? 8 : 10;
}
// While searching, a card names up to this many of the members that matched.
const MATCHED = 12;
const rated = computed(() => {
  const out: Record<string, { name: string; title: string; summary: string; href: string }[]> = {};
  for (const r of props.summary.rows) {
    if (r.compare || !r.scored) continue;
    for (const kind of targetKinds(r.sc)) {
      const scores = D.value.scores[r.name] ?? {};
      const eligible = (D.value.catalog[kind] ?? []).map(id => scores[id]).filter(s => s && s.level !== "skipped");
      if (!eligible.length) continue;
      const top = eligible.filter(s => s.level === r.top).length;
      const missing = eligible.filter(s => Object.values(s.rules ?? {}).includes("unknown")).length;
      const summary = fmt(top) + " of " + fmt(eligible.length) + " at " + r.top +
        (missing ? " · " + fmt(missing) + " with unrun checks" : "");
      (out[kind] ??= []).push({ name:r.name, title:r.sc.title || r.name, summary, href:hrefTo("scorecard/" + enc(r.name)) });
    }
  }
  return out;
});
// A member's name: its display name, else the name or path its fields give, else its id without the kind prefix.
function memberLabel(id: string) {
  const label = entityLabel(D.value, id);
  if (label !== id) return label;
  const fields = D.value.entities?.[id]?.fields ?? {};
  const named = [fields.title, fields.name].find(v => typeof v === "string" && v);
  return (named as string | undefined) ?? id.slice(id.indexOf(":") + 1);
}
// The members a card names. Only a search the kind itself does not match reads every member's name.
function members(ids: string[], q: string, kindHit: boolean) {
  const byName = Boolean(q) && !kindHit;
  const hits = byName ? ids.map(id => ({ id, label: memberLabel(id) })).filter(m => matches(q, m.label, m.id)) : null;
  const total = hits ? hits.length : ids.length;
  const shown = (hits ?? ids.slice(0, named(ids.length)).map(id => ({ id, label: memberLabel(id) }))).slice(0, byName ? MATCHED : named(ids.length));
  return {
    matched: total,
    list: shown.map(m => ({ ...m, state:props.summary.worstState.get(m.id), level: props.summary.worst[m.id] as string | undefined, href: hrefTo(catalogEntityPath(D.value, m.id)) })),
    more: total - shown.length,
  };
}

/** The words of the kind's own list, where each count leads. */
function waitsFor({ unrun, hollow }: { unrun: number; hollow: number }, of: number) {
  const part = (n: number, words: string) => n ? (n === of ? "" : fmt(n) + " ") + words : "";
  const parts = [part(hollow, "not assessed"), part(unrun, "provisional")].filter(Boolean);
  return parts.length ? " (" + parts.join(", ") + ")" : "";
}
function tile(k: string, group: Group, q = "") {
  const ids = idsOnSide(D.value, k, props.side);
  const scored = props.scored[k];
  const unscored = scored ? ids.filter(id => !props.summary.worst[id]).length : 0;
  const description = kindDescription(D.value, k);
  const parts = scored ? kindParts(props.summary, ids) : [];
  const byLevel: Record<string, number> = {};
  /** How many at a level still wait for a review or a check, so that the level may not hold. */
  const open: Record<string, { unrun: number; hollow: number }> = {};
  for (const p of parts) if (p.level !== "unscored") {
    byLevel[p.level] = (byLevel[p.level] || 0) + p.n;
    const waits = open[p.level] ??= { unrun: 0, hollow: 0 };
    if (p.unrun) waits.unrun += p.n;
    if (p.hollow) waits.hollow += p.n;
  }
  const weakest = Object.keys(byLevel).sort((a, b) => LADDER.indexOf(a) - LADDER.indexOf(b))[0];
  const title = kindTitle(D.value, k);
  const list = kindListPath(k, props.side, props.data.kinds);
  // Each count, and each segment of the bar, opens the kind's list at that level.
  const levelHref = (level: string, part?: Part) => {
    const path = levelPath(list, level, segmentEvidence(parts, part));
    return path === list ? undefined : hrefTo(path);
  };
  const kindHit = !q || matches(q, title, k, description, group.title);
  return {
    k, description, parts, scored, ids: ids.length, unscored, kindHit,
    members: members(ids, q, kindHit),
    standards: rated.value[k] ?? [],
    title,
    group: group.title,
    href: hrefTo(list),
    levelHref,
    quiet: !scored && !props.compared[k],
    count: plural(ids.length, "entity", "entities") + scorecardSplit(D.value, k) + (scored ? (unscored ? " · " + fmt(unscored) + " not scored" : "") : props.compared[k] ? " · compared" : workspace() && !anyScored.value ? "" : " · not scored"),
    why: unscored * 10 > ids.length ? unscoredSentence(description) : null,
    mix: Object.keys(byLevel).map(l => ({ text: fmt(byLevel[l]) + " " + ownLevel(D.value, k, l) + waitsFor(open[l], byLevel[l]), href: levelHref(l) })),
    weakest: weakest ?? "",
    weakestSort: weakest ? LADDER.indexOf(weakest) : 99,
  };
}
type Tile = ReturnType<typeof tile>;
const view = computed(() => {
  const all: Tile[] = [];
  const empty: Tile[] = [];
  const groups = props.groups.map(g => {
    const tiles = g.kinds.map(k => tile(k, g, query.value)).filter(t => t.kindHit || t.members.matched);
    for (const t of tiles) (t.ids ? all : empty).push(t);
    // Rated kinds first, in the group's declared order; kinds no scorecard rates after them.
    const live = tiles.filter(t => t.ids);
    return { ...g, tiles: [...live.filter(t => !t.quiet), ...live.filter(t => t.quiet)] };
  }).filter(g => g.tiles.length);
  const total = props.groups.reduce((n, g) => n + g.kinds.length, 0);
  const entities = props.groups.reduce((n, g) => n + (g.count || 0), 0);
  return { groups, all, empty, total, entities, shown: all.length + empty.length };
});
// The brief samples the portal's first populated group in its declared order.
// Searches still cover every group. The catalog keeps its full grid and cards.
const visible = computed(() => {
  if (!props.preview || query.value.trim()) return view.value.groups;
  return view.value.groups.slice(0,1).map(g => ({ ...g, tiles:g.tiles.slice(0,3) }));
});
const groupSub = (g: { count?: number; kinds: string[] }) => plural(g.count, "entity", "entities")
  + (g.kinds.length > 1 ? ": " + g.kinds.map(k => fmt(idsOnSide(D.value, k, props.side).length) + " " + kindTitle(D.value, k)).join(" · ") : "");

const COLUMNS: DataGridColumn<Tile>[] = [
  { id: "kind", header: "Kind", value: t => t.title, href: t => t.href, context: t => t.description ? firstSentence(t.description).replace(/`/g, "") : undefined, groupable: false, size: 300 },
  { id: "group", header: "Group", value: t => t.group, aggregate: "count", size: 180 },
  { id: "entities", header: "Entities", value: t => t.ids, groupable: false, size: 100 },
  { id: "weakest", header: "Lowest level", value: t => t.weakest, presentation: "level", sortValue: t => t.weakestSort, size: 140 },
  { id: "mix", header: "Each entity at its weakest level", value: t => t.scored ? t.mix.map(m => m.text).join(" · ") : "not scored", groupable: false, size: 260 },
  { id: "unscored", header: "Not scored", value: t => t.scored ? t.unscored : t.ids, groupable: false, size: 110 },
];
</script>

<template>
  <section :class="{ 'meta-catalog': meta }">
    <div class="head"><h2>{{ heading ?? (meta ? modelTitle(workspace()) : "Catalog") }}</h2><span class="sub">{{ plural(view.entities, "entity", "entities") + " in " + plural(view.total, "kind") + " and " + plural(groups.length, "group") }}</span></div>
    <p v-if="preview" class="lede">Search the whole inventory and its standards. <a :href="catalogLink">Open the full catalog →</a></p>
    <p v-else class="lede">{{ data.publicCatalog ? "Browse the repositories published by this portal." : meta ? "The portal's own model: its scorecards and rules, the kinds and fields they read, the rubrics and assessments behind judged rules, and the tracks and campaigns that organize the work. Meta-standards rate these." : data.sources ? "Browse entities from the local portal and federated repositories by kind." : workspace() && !anyScored ? "Everything in this portal, by kind. Pick a kind to list and filter it." : "What this portal lists about the repository, grouped by what it is about." }}<template v-if="side && other">{{ " " }}<a :href="hrefTo(meta ? 'catalog' : 'catalog?role=meta')">{{ meta ? "The work's kinds →" : workspace() ? "See how this portal is set up →" : plural(other, "kind") + " of the portal's own model are in the meta-catalog →" }}</a></template></p>
    <details v-if="!data.publicCatalog && !preview && (anyScored || !workspace())" class="kinds-legend">
      <summary>What the levels and colors mean</summary>
      <p>A scorecard has levels, from bronze through silver to gold, which is the best. None means that not even the first is reached. The bar under a kind shows each entity's lowest level across the scorecards that rate it. Some kinds name their levels themselves.</p>
      <div class="legend">
      <span v-for="l in LEGEND" :key="l"><span v-if="l === 'unscored'" class="dot unscored"></span><span v-else class="dot" :style="'background:' + fill(l)"></span>{{ l === "unscored" ? "not scored: out of every scorecard's scope, or none has run on it" : l }}</span>
      <span v-if="states.includes('hollow')"><span class="dot hatch" :style="'--seg:' + fill('bronze')"></span>striped: not assessed, so the level waits for a review</span>
      <span v-if="states.includes('unrun')"><span class="dot dots" :style="'--seg:' + fill('silver')"></span>◌ dotted: provisional, checks not run in this build</span>
      </div>
    </details>
    <CollectionView v-model:layout="layout" :query="query" noun="kinds" :shown="view.shown" :total="view.total" :search-label="preview ? 'Search kinds or entities, scorecards and rules' : 'Search kinds or entities'" @update:query="changed">
      <template v-if="preview" #notice>
        <ReportSearch v-if="query.trim()" :data="data" :query="query" />
        <p v-else-if="layout === 'cards' && view.all.length > 3" class="sub">Preview of {{ plural(visible[0].tiles.length,'kind') }} · Levels show the lowest result for each entity.</p>
      </template>
      <template #empty><p class="sk-collection-empty">{{ reading() && !query.trim() && !view.total ? "No kind has been read yet. The list fills in by itself." : "No kind or entity matches." }}</p></template>
      <template #cards>
        <div v-for="g in visible" :key="g.name" class="kgroup">
          <div class="kgh"><h3>{{ g.title }}</h3><span v-if="!preview" class="sub kgs">{{ groupSub(g) }}</span></div>
          <p v-if="g.description" class="sub kgd">{{ g.description }}</p>
          <div class="kinds-masonry" :data-few="g.tiles.length <= 4 ? '' : undefined">
            <article v-for="t in g.tiles" :key="t.k" :class="['kcard', { quiet: t.quiet, 'sk-meta-surface': meta }]">
              <h4 class="kcard-h"><a :href="t.href" :title="t.description ? t.description.replace(/`/g, '') : undefined">{{ t.title }}</a><span class="kcard-n">{{ t.members.matched !== t.ids ? fmt(t.members.matched) + " of " : "" }}{{ fmt(t.ids) }}</span></h4>
              <small v-if="t.description" class="kcard-d"><RichText :text="firstSentence(t.description)" /></small>
              <ul v-if="t.members.list.length" class="kcard-m" :aria-label="t.title + ' members'">
                <li v-for="m in t.members.list" :key="m.id">
                  <span :class="['dot', { unscored: !m.level, hatch:m.state === 'hollow', dots:m.state === 'unrun' }]"
                    :style="m.level ? { '--seg':fill(m.level), backgroundColor:m.state ? undefined : fill(m.level) } : undefined"
                    :title="m.level ? 'weakest level: ' + ownLevel(data, t.k, m.level) : 'not scored'"></span>
                  <a :href="m.href" :title="m.label">{{ m.label }}</a>
                  <small v-if="m.level" :class="t.mix.length > 1 ? 'kcard-l' : 'sr'">{{ ownLevel(data, t.k, m.level) }}</small>
                  <span v-if="m.state" class="sr">{{ m.state === 'hollow' ? 'Not assessed' : 'Not run' }}</span>
                </li>
                <li v-if="t.members.more" class="kcard-more"><a :href="t.href">{{ fmt(t.members.more) + " more →" }}</a></li>
              </ul>
              <small v-if="t.why" class="kwhy"><RichText :text="t.why" /></small>
              <template v-if="t.scored && t.members.matched === t.ids">
                <LevelBar v-if="t.parts.length" :parts="t.parts" cls="xs" :href-for="t.levelHref" />
                <small v-if="t.mix.length" class="kmix" title="Each entity counted at its weakest level"><template v-for="(m, i) in t.mix" :key="i">{{ i ? " · " : "" }}<a v-if="m.href" :href="m.href">{{ m.text }}</a><template v-else>{{ m.text }}</template></template></small>
              </template>
              <small v-else class="kmix">{{ t.count }}</small>
              <ul v-if="!preview && t.standards.length" class="kcard-s" aria-label="Scorecards and the share of entities at their top level">
                <li v-for="s in t.standards" :key="s.name"><a :href="s.href">{{ s.title }}</a><span>{{ s.summary }}</span></li>
              </ul>
            </article>
          </div>
        </div>
      </template>
      <template #grid>
        <DataGrid :columns="COLUMNS" :rows="view.all" :row-key="t => t.k" :caption="plural(view.all.length, 'kind')" leaf-noun="kinds" height="none" :initial-sort="[{ id: 'weakest' }]" />
      </template>
    </CollectionView>
    <p v-if="view.empty.length && (!preview || query.trim())" class="sub kempty">{{ plural(view.empty.length, "kind has", "kinds have") + " no entities in this snapshot: " }}<template v-for="(t, i) in view.empty" :key="t.k">{{ i ? ", " : "" }}<a :href="t.href">{{ t.title }}</a></template>.</p>
  </section>
</template>
