<script setup lang="ts">
/**
 * Find the standard that evaluates a particular set of records.
 * @pageId scorecards
 * @audience owner
 * @task find-scorecard
 * @alternative overview.outcomes - The outcome map groups results by their verdict.
 */
/**
 * Every scorecard, grouped by track and weakest first, with a search over name, id, kind and basis
 * (`scorecardIndex`). Long groups show their weakest few; scorecards with every entity at the top fold.
 */
import { targetTitle } from "../lib/scorecard-target";
import { currentRoute, hrefTo, replaceRoute } from "../lib/nav";
import { computed, nextTick, reactive, ref, watch } from "vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import BasisIcon from "../components/BasisIcon.vue";
import LevelLegend from "../components/LevelLegend.vue";
import MoverLine from "../components/MoverLine.vue";
import RoleNote from "../components/RoleNote.vue";
import { BASIS, basisCounts } from "../lib/basis";
import { levelName, verifiedMover } from "../lib/campaigns";
import { useGridView } from "@seikika/ui/grid-view";
import { ONLY_LEVEL } from "../lib/levels";
import { capsRepo, isTop, title } from "../lib/rings";
import { kindListPath, trackPath, type Route } from "../lib/routes";
import { LADDER, floorOf } from "../lib/rules";
import { noFacts, type Row, type Summary } from "../lib/summary";
import { trackStats, tracksSorted } from "../lib/tracks";
import { plural } from "../lib/words";
import type { ReportData } from "../types";
import ScorecardIndexRow from "./ScorecardIndexRow.vue";
import CollectionView from "@seikika/ui/components/CollectionView.vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import { useListLayout } from "../lib/list-layout";
import { trackTitle } from "../lib/tracks";
import { scPurpose } from "../lib/words";
import { enc } from "../lib/href";

const props = defineProps<{ data: ReportData; summary: Summary; route: Route }>();
interface Group { name: string | null; title: string; rows: Row[] }
const meta = computed(() => props.route.query?.role === "meta");
const layout = useListLayout(() => props.route, () => meta.value ? "meta-scorecards" : "scorecards");


const standards = computed(() => props.summary.rows.filter(r => !r.compare));
const factors = computed(() => props.summary.rows.length - standards.value.length);
const groups = computed(() => {
  const out: Group[] = tracksSorted(props.data, props.summary)
    .filter(t => !t.compare && t.cards.length)
    // trackStats' cards are untyped in lib; each carries its scorecard row.
    .map(t => ({ name: t.name, title: t.def.title || t.name, rows: t.cards.map((c: { row: Row }) => c.row) }));
  const placed: Record<string, boolean> = {};
  for (const g of out) for (const r of g.rows) placed[r.name] = true;
  const loose = standards.value.filter(r => !placed[r.name]);
  if (loose.length) out.push({ name: null, title: "Not in a track", rows: loose });
  return out;
});
const mixedBases = computed(() => standards.value.some(r => basisCounts(r.sc.rules).judged) && standards.value.some(r => basisCounts(r.sc.rules).measured));
const anyScored = computed(() => standards.value.some(r => r.scored > 0));
const keyOpen = !matchMedia("(max-width:640px)").matches;

// The list redraws on each search, as a fresh list: folds and show-more toggles start closed again.
const search = ref("");
watch(search, () => draw());
const generation = ref(0);
const restOpen = reactive<Record<string, boolean>>({});
const restBuilt = reactive<Record<string, boolean>>({});
const doneBuilt = reactive<Record<string, boolean>>({});
const input = ref<HTMLInputElement>();
function draw() {
  generation.value++;
  for (const k of Object.keys(restOpen)) delete restOpen[k];
  for (const k of Object.keys(restBuilt)) delete restBuilt[k];
  for (const k of Object.keys(doneBuilt)) delete doneBuilt[k];
  // The meta-standards index keeps its role, and the list its layout, while the search changes.
  const params = new URLSearchParams();
  if (props.route.query?.role === "meta") params.set("role", "meta");
  if (search.value) params.set("q", search.value);
  // The layout switch writes `?view=` without a route event, so read it from the address itself.
  const view = new URLSearchParams(currentRoute().split("?")[1] || "").get("view");
  if (view) params.set("view", view);
  replaceRoute("scorecards" + (params.size ? "?" + params : ""));
}
watch(() => props.route, route => {
  search.value = (route.query || {}).q || "";
  draw();
}, { immediate: true });
function only(b: keyof typeof BASIS) {
  search.value = BASIS[b].label.toLowerCase();
  draw();
}
function clear() {
  search.value = "";
  draw();
  input.value?.focus();
}

const SHOWN = 4;
const shown = computed(() => {
  const D = props.data;
  const q = search.value.toLowerCase();
  const hit = (r: Row) => {
    const basis: keyof typeof BASIS = basisCounts(r.sc.rules).judged ? "judged" : "measured";
    const basisWords = BASIS[basis].label.toLowerCase() + (basis === "judged" ? " judged by an agent assessed" : " measured deterministic mechanical");
    return !q || r.name.toLowerCase().indexOf(q) >= 0 || title(D, r.name).toLowerCase().indexOf(q) >= 0 || targetTitle(D, r.sc).toLowerCase().indexOf(q) >= 0 || basisWords.indexOf(q) >= 0;
  };
  // Without a search, scorecards whose every entity is at the top level fold under one row, so the
  // work left leads each group. One that caps the repository stays out: its top level is the blocker.
  const doneOf = (r: Row) => !q && r.scored > 0 && r.topShare === 100 && !capsRepo(D, r.name, floorOf(D, r.name));
  return groups.value
    .map(g => ({ g, rows: g.rows.filter(hit) }))
    .filter(x => x.rows.length)
    .map(x => {
      let done = x.rows.filter(doneOf);
      if (done.length < 2) done = [];
      let open = x.rows.filter(r => done.indexOf(r) < 0);
      // A long group shows its weakest few; the rest open in place, so each track's debt scans first.
      const rest = !q && open.length > SHOWN + 1 ? open.slice(SHOWN) : [];
      if (rest.length) open = open.slice(0, SHOWN);
      const byLevel: Record<string, number> = {};
      const topAt: Record<string, number> = {};
      const seen: string[] = [];
      for (const r of x.rows) {
        const f = floorOf(D, r.name);
        if (!f) continue;
        if (!byLevel[f]) seen.push(f);
        byLevel[f] = (byLevel[f] || 0) + 1;
        if (isTop(D, r.name, f) && !ONLY_LEVEL.has(f) && LADDER.indexOf(f) < LADDER.length - 1) topAt[f] = (topAt[f] || 0) + 1;
      }
      const mix = q ? "" : seen
        .sort((a, b) => {
          const ra = LADDER.indexOf(a);
          const rb = LADDER.indexOf(b);
          return (ra < 0 ? 9 : ra) - (rb < 0 ? 9 : rb);
        })
        .map(l => byLevel[l] + " at " + levelName(l) + (topAt[l] ? " (" + topAt[l] + " at its top level)" : ""))
        .join(" · ");
      const lead = x.g.name ? verifiedMover(D, trackStats(D, props.summary, x.g.name).cards) : null;
      return {
        key: x.g.name ?? "",
        g: x.g,
        rows: x.rows,
        open, rest, done, lead,
        sub: " · " + plural(x.rows.length, "scorecard") + (x.g.name ? ", weakest first" : "") + (mix ? "; by lowest level, " + mix : ""),
      };
    });
});
function toggleRest(event: MouseEvent, key: string) {
  const opening = !restOpen[key];
  if (opening) restBuilt[key] = true;
  restOpen[key] = opening;
  const rows = (event.currentTarget as HTMLElement).closest(".sc-rows");
  if (opening) nextTick(() => rows?.querySelector<HTMLElement>(".sc-rest a")?.focus());
}
function toggleDone(event: Event, key: string) {
  if ((event.currentTarget as HTMLDetailsElement).open) doneBuilt[key] = true;
}

const debt = computed(() => {
  const highest = groups.value
    .map(group => ({ group, atNone: group.rows.filter(row => row.none > 0).length }))
    .sort((a, b) => b.atNone - a.atNone)[0];
  return groups.value.length > 1 && highest?.atNone ? highest : null;
});
const list = ref<HTMLElement>();
async function toDebt() {
  const highest = debt.value;
  if (!highest) return;
  search.value = "";
  draw();
  await nextTick();
  const group = list.value?.querySelectorAll(".sc-group")[groups.value.indexOf(highest.group)];
  const heading = group?.querySelector("h3");
  group?.scrollIntoView({ block: "start" });
  if (heading) {
    heading.tabIndex = -1;
    heading.focus({ preventScroll: true });
  }
}
// The grid: one row per scorecard, every one listed, sortable and groupable.
const gridRows = computed(() => shown.value.flatMap(x => [...x.open, ...x.rest, ...x.done]).map(r => {
  const floor = floorOf(props.data, r.name);
  const counts = basisCounts(r.sc.rules);
  return {
    name: r.name, title: title(props.data, r.name), href: hrefTo("scorecard/" + enc(r.name)),
    purpose: scPurpose(r.sc) || "", kind: targetTitle(props.data, r.sc), kindKey: r.sc.trait || r.sc.kind || "",
    kindHref: r.sc.kind && props.data.catalog?.[r.sc.kind] ? hrefTo(kindListPath(r.sc.kind, meta.value ? "meta" : undefined, props.data.kinds)) : undefined,
    track: r.sc.track ? trackTitle(props.data, r.sc.track) : "Not in a track", trackKey: r.sc.track || "",
    trackHref: r.sc.track && props.data.tracks?.[r.sc.track] ? hrefTo(trackPath(props.data, r.sc.track)) : undefined,
    floor: floor || "", floorSort: floor ? LADDER.indexOf(floor) : 99,
    top: r.scored ? r.topShare + "%" : "—", topSort: r.scored ? r.topShare : -1,
    none: r.none, entities: r.scored,
    basis: counts.judged && counts.measured ? "both" : counts.judged ? BASIS.judged.label : BASIS.measured.label,
    rules: Object.keys(r.sc.rules || {}).length,
  };
}));
type GridRow = (typeof gridRows.value)[number];
const COLUMNS: DataGridColumn<GridRow>[] = [
  { id: "scorecard", header: "Scorecard", value: r => r.title, href: r => r.href, context: r => r.purpose || undefined, groupable: false, size: 300 },
  { id: "track", header: "Track", value: r => r.track, href: r => r.trackHref, groupKey: r => r.trackKey, size: 200 },
  { id: "kind", header: "Rates", value: r => r.kind, href: r => r.kindHref, groupKey: r => r.kindKey, size: 160 },
  { id: "floor", header: "Lowest level", value: r => r.floor, presentation: "level", sortValue: r => r.floorSort, size: 140 },
  { id: "top", header: "At the top level", value: r => r.top, sortValue: r => r.topSort, groupable: false, size: 140 },
  { id: "none", header: "At none", value: r => r.none, groupable: false, size: 100 },
  { id: "entities", header: "Rated", value: r => r.entities, groupable: false, size: 90 },
  { id: "rules", header: "Rules", value: r => r.rules, groupable: false, size: 80, visible: false },
  { id: "basis", header: "Decided", value: r => r.basis, size: 140, visible: false },
];
const totalRows = computed(() => standards.value.length);
// The grid keeps a reader's grouping, columns, filter and sort, per side.
const gridView = useGridView(() => "seikika.grid.v1:" + (meta.value ? "meta-scorecards" : "scorecards"), () => ({
  grouping: [], columnOrder: [], columnVisibility: {}, pinned: ["scorecard"], filters: [], match: "all", sorting: [{ id: "floor" }],
}));
const { grouping: gridGrouping, columnOrder, columnVisibility, pinned, filters, match, sorting } = gridView;
const GROUPINGS = [["", "No grouping"], ["track", "Track"], ["kind", "Kind rated"]] as const;
const groupBy = computed({
  get: () => gridGrouping.value[0] ?? "",
  set: value => { gridGrouping.value = value ? [value] : []; },
});
const shownRows = computed(() => gridRows.value.length);
</script>

<template>
  <section :key="JSON.stringify(route.query ?? {})" class="sc-index">
    <div class="head"><h2>{{ meta ? "Meta-scorecards" : "Scorecards" }}</h2><span class="sub">{{ plural(standards.length, "scorecard") + (groups.length > 1 ? " in " + plural(groups.length, "group") : "") }}</span></div>
    <p v-if="debt" class="sc-debt"><button type="button" class="link" @click="toDebt">{{ debt.group.title }}</button>{{ " has the most scorecards with an entity at none (" + debt.atNone + " of " + debt.group.rows.length + ")." }}</p>
    <p class="lede">{{ "Each scorecard rates every entity of one kind against levels of rules; the medal is its weakest entity's level, and the bar shows where the rest stand. A standard's medal is about that work. A meta-standard's medal is about whether the standard is well-formed. " + (Object.keys(data.tracks || {}).length ? "They are grouped by track, the line of work each one serves. " : "") + "Open one for its failures, entities and what each level needs." }}<span
      v-if="factors">{{ " The " + plural(factors, "comparison factor") + " against a rival are on " }}<a :href="hrefTo('compare')">the Compare tab</a>.</span></p>
    <RoleNote :roles="standards.map(r => scorecardRole(r.sc))" />
    <div v-if="noFacts(summary)" class="next" style="margin:8px 0"><b>Nothing is scored yet. Next: </b>run <code>seikika doctor</code> to see which connector or tool is missing, then <code>seikika report</code> again.</div>
    <details v-if="anyScored" class="keyd" :open="keyOpen"><summary>How to read the bars</summary><LevelLegend :data="data" :rows="standards" /></details>
    <CollectionView v-model:layout="layout" v-model:query="search" noun="scorecards" :shown="shownRows" :total="totalRows" search-label="Find a scorecard by name, id, kind or how it's decided">
      <template #filters>
        <label v-if="layout === 'grid'" class="collection-filter"><span class="sr">Group by</span><select v-model="groupBy"><option v-for="[value, text] in GROUPINGS" :key="value" :value="value">{{ value ? "Group by " + text.toLowerCase() : text }}</option></select></label>
<p v-if="mixedBases" class="sub" style="margin:0">Show only: <button class="link" @click="only('judged')"><BasisIcon basis="judged" />{{ " " + BASIS.judged.label }}</button>{{ " · " }}<button class="link" @click="only('measured')"><BasisIcon basis="measured" />{{ " " + BASIS.measured.label }}</button></p>
      </template>
      <template #empty><div class="empty">{{ "No scorecards match “" + search + "”. " }}<button class="link" @click="clear">Clear search</button></div></template>
      <template #grid><DataGrid v-model:grouping="gridGrouping" v-model:column-order="columnOrder" v-model:column-visibility="columnVisibility" v-model:pinned="pinned"
        v-model:filters="filters" v-model:match="match" v-model:sorting="sorting"
        :columns="COLUMNS" :rows="gridRows" :row-key="r => r.name" :caption="plural(gridRows.length, 'scorecard')" leaf-noun="scorecards" height="none" /></template>
      <template #cards>
    <div ref="list">
      <template v-for="gen in [generation]" :key="gen">
        <template v-if="shown.length">
          <div v-for="x in shown" :key="x.key" class="sc-group">
            <h3 v-if="!(groups.length === 1 && !x.g.name)"><a v-if="x.g.name" :href="hrefTo(trackPath(data, x.g.name))">{{ x.g.title }}</a><template v-else>{{ x.g.title }}</template><span class="sub">{{ x.sub }}</span></h3>
            <div v-if="x.lead" class="tnext" style="margin:0 0 8px"><b>Next: </b><MoverLine :data="data" :mover="x.lead" /></div>
            <div class="sc-rows">
              <div class="sc-head" aria-hidden="true"><span></span><span>Scorecard</span><span>Entities by level</span><span>Lowest level</span></div>
              <ScorecardIndexRow v-for="r in x.open" :key="r.name" :data="data" :row="r" />
              <div class="sc-rest" :hidden="!restOpen[x.key]"><template v-if="restBuilt[x.key]"><ScorecardIndexRow v-for="r in x.rest" :key="r.name" :data="data" :row="r" /></template></div>
              <div v-if="x.rest.length" class="more"><button class="link sc-more" :aria-expanded="restOpen[x.key] ? 'true' : 'false'" @click="toggleRest($event, x.key)">{{ restOpen[x.key] ? "Show only the weakest " + SHOWN : "Show the other " + plural(x.rest.length, "scorecard") + " in " + x.g.title }}</button></div>
              <details v-if="x.done.length" class="sc-done" @toggle="toggleDone($event, x.key)">
                <summary><span class="topmark">{{ "✓ " + plural(x.done.length, "scorecard") + " with every entity at the top level" }}</span><small>{{ x.done.map(r => title(data, r.name)).join(", ") }}</small></summary>
                <div class="sc-done-rows"><template v-if="doneBuilt[x.key]"><ScorecardIndexRow v-for="r in x.done" :key="r.name" :data="data" :row="r" /></template></div>
              </details>
            </div>
          </div>
        </template>
      </template>
    </div>
      </template>
    </CollectionView>
  </section>
</template>
