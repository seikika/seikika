<script lang="ts">
export interface Owned { id: string; levels: Record<string, unknown>; failing: string[] }
</script>

<script setup lang="ts">
import { computed } from "vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import type { DataGridFilter } from "@seikika/ui/data-grid";
import { useGridView } from "@seikika/ui/grid-view";
import { keptInPlace } from "@seikika/ui/place";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { ROLE, roleFromId, scorecardRole } from "@seikika/ui/standard-role";
import type { ReportData } from "@seikika/astro-report/types";
import { lifecycleTone, words } from "@seikika/ui/entity";
import { browsable, fieldsOf, kindTitle, titleOf } from "../catalog";
import type { ApiResult } from "../api";
import { lifecycleSummary } from "../attention";
import PortalStatus from "./PortalStatus.vue";

const props = defineProps<{ data: ReportData; visibleEntities: Record<string, string>; result: ApiResult | null; owned?: Owned[]; reading?: number }>();
const scorecardTitles = computed(() => Object.fromEntries(Object.entries(props.data.scorecards).map(([name, card]) => [name, card.title || name])));
const emit = defineEmits<{ retry: [] }>();
const filters = keptInPlace<DataGridFilter[]>("teams", []);

const levelOrder = ["none", "bronze", "silver", "gold"];
function levelRank(level: string) {
  const index = levelOrder.indexOf(level);
  return index < 0 ? levelOrder.length : index;
}
function worstLevel(levels: Record<string, unknown>) {
  const names = Object.values(levels).filter((level): level is string => typeof level === "string" && level !== "");
  if (!names.length) return "not scored";
  return names.reduce((low, level) => levelRank(level) < levelRank(low) ? level : low);
}

interface TeamRow {
  id: string;
  title: string;
  description: string;
  facts: Record<string, { text: string; href?: string }>;
  href: string;
  kind: string;
  worst: string;
  failing: string;
  levels: Record<string, string>;
}
const said = (value: unknown) => typeof value === "string" ? value : "";
/** Facts most catalogs give their entities. A column shows when one of the rows has it. */
const FACTS = [{ field: "type", label: "Type" }, { field: "lifecycle", label: "Lifecycle" }, { field: "system", label: "System" }];
function factsOf(id: string) {
  const fields = fieldsOf(props.data, id);
  return Object.fromEntries(FACTS.flatMap(({ field }) => {
    const value = said(fields[field]);
    if (!value) return [];
    const known = Object.hasOwn(props.visibleEntities, value);
    return [[field, { text: known ? titleOf(props.data, value) : value, href: known ? "#entity/" + encodeURIComponent(value) : undefined }]];
  }));
}
/** `card/rule` as the scorecard titles the rule, else its name in words. */
function ruleTitle(name: string) {
  const at = name.indexOf("/");
  return props.data.scorecards[name.slice(0, at)]?.rules?.[name.slice(at + 1)]?.title ?? words(name.slice(at + 1)).replace(/^./, letter => letter.toUpperCase());
}
/** Nothing fails where nothing was checked, and that is no reason to say that every rule is met. */
function standing({ failing, levels }: { failing: string[]; levels: Record<string, unknown> }) {
  if (failing.length) return failing.map(name => "“" + ruleTitle(name) + "”").join(", ");
  return Object.values(levels).some(level => level && level !== "skipped") ? "Meets every rule" : "No rule applies";
}
/** The kinds a portal holds most of are the ones its teams work on. */
const kindOrder = (id: string) => -(props.data.catalog[props.visibleEntities[id]]?.length ?? 0);
const rows = computed<TeamRow[]>(() => (props.owned ?? []).map(entity => ({
  id: entity.id,
  title: titleOf(props.data, entity.id),
  description: said(fieldsOf(props.data, entity.id).description),
  facts: factsOf(entity.id),
  href: "#entity/" + encodeURIComponent(entity.id),
  kind: kindTitle(props.data, props.visibleEntities[entity.id] ?? ""),
  worst: worstLevel(entity.levels),
  failing: standing(entity),
  levels: Object.fromEntries(Object.entries(entity.levels).flatMap(([name, level]) => typeof level === "string" ? [[name, level]] : [])),
})).sort((a, b) => levelRank(a.worst) - levelRank(b.worst) || kindOrder(a.id) - kindOrder(b.id) || a.title.localeCompare(b.title)));
function cardLabel(name: string) {
  const title = scorecardTitles.value[name] ?? name;
  const role = scorecardRole(props.data.scorecards[name]);
  return role ? title + " (" + ROLE[role].label.toLowerCase() + ")" : title;
}
const teams = computed<string[]>(() => props.result?.status === 200 ? ((props.result.body.teams ?? []) as string[]).filter(id => Object.hasOwn(props.visibleEntities, id)) : []);
const scorecards = computed(() => {
  const names = new Set<string>();
  for (const entity of props.owned ?? []) for (const name of Object.keys(entity.levels)) names.add(name);
  return [...names].sort((a, b) => (scorecardTitles.value[a] ?? a).localeCompare(scorecardTitles.value[b] ?? b));
});
const roles = computed(() => new Set(scorecards.value.map(name => scorecardRole(props.data.scorecards[name]))));
/** What falls to the reader's teams because it names no owner. It is not in the table. Teams and people have none. */
const byDefault = computed(() => teams.value.map(id => ({ id, count: Object.entries(props.data.views ?? {})
  .filter(([entity, { owner }]) => !["Group", "User"].includes(props.visibleEntities[entity]) && browsable(props.data, props.visibleEntities[entity] ?? "") && owner?.owner === id && (owner.source === "kind" || owner.source === "portal")).length })).filter(({ count }) => count));
const summary = computed(() => lifecycleSummary(props.data, rows.value.map(row => row.id)));
const factColumns = computed(() => FACTS.filter(({ field }) => rows.value.some(row => row.facts[field])));
const columns = computed<DataGridColumn<TeamRow>[]>(() => {
  const defined: DataGridColumn<TeamRow>[] = [
    {
      id: "entity", header: "Name", group: "Identity", size: 260, groupable: false,
      value: row => row.title, href: row => row.href, context: row => {
        const kind = props.visibleEntities[row.id];
        const role = kind === "Scorecard" || kind === "Rule" ? roleFromId(props.data.scorecards, row.id) : null;
        return [row.kind, role ? ROLE[role].label : ""].filter(Boolean).join(" · ");
      },
    },
    {
      id: "worst", header: "Weakest level", group: "Standing", size: 140,
      value: row => row.worst, sortValue: row => levelRank(row.worst), presentation: "level",
    },
    {
      id: "failing", header: "Does not meet", group: "Standing", size: 220, groupable: false,
      value: row => row.failing,
    },
  ];
  for (const name of scorecards.value) {
    defined.push({
      id: "level:" + name,
      header: cardLabel(name),
      group: "Scorecards",
      size: 140,
      value: row => row.levels[name] ?? "",
      sortValue: row => row.levels[name] ? levelRank(row.levels[name]) : undefined,
      presentation: "level",
    });
  }
  return defined;
});
const viewKey = computed(() => "seikika.grid.teams:" + location.pathname + ":" + (props.data.portal ?? "") + ":" + (props.data.viewer ?? ""));
const { grouping, columnOrder, columnVisibility, pinned, reset, changed } = useGridView(() => viewKey.value, () => ({
  grouping: [], columnOrder: [], columnVisibility: {}, pinned: ["entity"],
}));
</script>

<template>
  <SectionCard title="What your teams own" heading="h2" class="portal-teams">
    <p v-if="teams.length" class="sub">You are in <template v-for="(id, i) in teams" :key="id">{{ i ? ", " : "" }}<a :href="'#entity/' + encodeURIComponent(id)">{{ titleOf(data, id) }}</a></template>. A team’s page lists its members and everything it owns.<template v-for="{ id, count } in byDefault" :key="id">{{ " " }}{{ titleOf(data, id) }} also answers for <a href="#catalog">{{ count.toLocaleString() }} {{ count === 1 ? "entity" : "entities" }}</a> that {{ count === 1 ? "names" : "name" }} no owner. {{ count === 1 ? "It is" : "They are" }} not in this list.</template></p>
    <PortalStatus v-if="!owned && result?.status !== 200" :result="result" loading="Loading what your teams own…" @retry="emit('retry')" />
    <p v-else-if="!owned" class="sub" role="status">The catalog changed while this page loaded. Loading the newer one…</p>
    <p v-else-if="!owned.length && reading" class="sub" role="status">Nothing your teams own has been read yet.</p>
    <p v-else-if="!owned.length" class="sub">You see nothing yet that your teams own.</p>
    <template v-else-if="!scorecards.length">
      <p class="sub">{{ rows.length }} {{ rows.length === 1 ? "entity" : "entities" }}<template v-if="summary">: {{ summary }}</template></p>
      <table class="portal-list">
        <thead><tr><th scope="col">Name</th><th scope="col">Kind</th><th v-for="column in factColumns" :key="column.field" scope="col">{{ column.label }}</th></tr></thead>
        <tbody>
          <tr v-for="row in rows" :key="row.id">
            <td><a :href="row.href">{{ row.title }}</a><span v-if="row.description" class="sub">{{ row.description }}</span></td>
            <td data-label="Kind">{{ row.kind }}</td>
            <td v-for="column in factColumns" :key="column.field" :data-label="column.label" :data-empty="row.facts[column.field] ? undefined : ''">
              <a v-if="row.facts[column.field]?.href" :href="row.facts[column.field].href">{{ row.facts[column.field].text }}</a><span v-else-if="column.field === 'lifecycle' && lifecycleTone(row.facts.lifecycle?.text)" class="sk-badge" :data-tone="lifecycleTone(row.facts.lifecycle.text)">{{ row.facts.lifecycle.text }}</span><template v-else>{{ row.facts[column.field]?.text }}</template>
            </td>
          </tr>
        </tbody>
      </table>
    </template>
    <template v-else>
      <p class="sub">Weakest level first. None means that the first level is not reached yet. Hide scorecards you are not working on; this browser keeps that layout.</p>
      <p v-if="roles.has('meta')" class="sub">A column marked meta-standard scores a standard itself. Gold there means well-formed, not that the work passed.<template v-if="roles.has('standard')"> A column marked standard scores the work.</template></p>
      <button v-if="changed" type="button" class="portal-reset" @click="reset">Reset columns</button>
      <DataGrid v-model:filters="filters" v-model:grouping="grouping" v-model:column-order="columnOrder"
        v-model:column-visibility="columnVisibility" v-model:pinned="pinned"
        :columns="columns" :rows="rows" :row-key="row => row.id"
        :caption="rows.length + (rows.length === 1 ? ' owned entity' : ' owned entities')"
        leaf-noun="entities" :initial-sort="[{ id: 'worst' }]" height="min(50vh, 22rem)" place="teams" />
    </template>
  </SectionCard>
</template>
