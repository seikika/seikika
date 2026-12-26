<script setup lang="ts">
import { computed, watch } from "vue";
import DataGrid from "@seikika/ui/components/DataGrid.vue";
import type { DataGridColumn } from "@seikika/ui/data-grid";
import { useGridView } from "@seikika/ui/grid-view";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { ROLE, roleFromId, scorecardRole, type ScorecardShape } from "@seikika/ui/standard-role";
import { usePortalRequest } from "../requests";
import PortalStatus from "./PortalStatus.vue";

const props = defineProps<{
  visibleEntities: Record<string, string>;
  snapshot?: string | number | null;
  scorecardTitles?: Record<string, string>;
  scorecards?: Record<string, ScorecardShape>;
  portal?: string;
  viewer?: string;
}>();
const emit = defineEmits<{ update: [] }>();
const { result, reload } = usePortalRequest(() => "/v1/views/home");
type Owned = { id: string; levels: Record<string, unknown>; failing: string[] };
const owned = computed(() => {
  if (result.value?.status !== 200 || result.value.snapshot !== String(props.snapshot)) return;
  return (result.value.body.owned as Owned[]).filter(item => Object.hasOwn(props.visibleEntities, item.id));
});
watch(() => props.snapshot, reload);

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
  href: string;
  kind: string;
  worst: string;
  failing: string;
  levels: Record<string, string>;
}
const rows = computed<TeamRow[]>(() => (owned.value ?? []).map(entity => ({
  id: entity.id,
  href: "#entity/" + encodeURIComponent(entity.id),
  kind: props.visibleEntities[entity.id] ?? "",
  worst: worstLevel(entity.levels),
  failing: entity.failing.length ? entity.failing.join(", ") : "No failing rules",
  levels: Object.fromEntries(Object.entries(entity.levels).flatMap(([name, level]) => typeof level === "string" ? [[name, level]] : [])),
})).sort((a, b) => levelRank(a.worst) - levelRank(b.worst) || a.id.localeCompare(b.id)));
function cardLabel(name: string) {
  const title = props.scorecardTitles?.[name] ?? name;
  const role = scorecardRole(props.scorecards?.[name]);
  return role ? title + " (" + ROLE[role].label.toLowerCase() + ")" : title;
}
const weakestLine = computed(() => rows.value.filter(row => row.worst === "none").slice(0, 3).map(row => {
  const cards = Object.entries(row.levels).filter(([, level]) => level === "none").map(([name]) => cardLabel(name));
  return row.id + (cards.length ? " is none on " + cards.join(" and ") : " has no level");
}).join(". "));
const teams = computed<string[]>(() => result.value?.status === 200 ? (result.value.body.teams as string[]).filter(id => Object.hasOwn(props.visibleEntities, id)) : []);
const scorecards = computed(() => {
  const names = new Set<string>();
  for (const entity of owned.value ?? []) for (const name of Object.keys(entity.levels)) names.add(name);
  return [...names].sort((a, b) => (props.scorecardTitles?.[a] ?? a).localeCompare(props.scorecardTitles?.[b] ?? b));
});
const mixedScorecards = computed(() => {
  const roles = scorecards.value.map(name => scorecardRole(props.scorecards?.[name]));
  return roles.includes("standard") && roles.includes("meta");
});
const columns = computed<DataGridColumn<TeamRow>[]>(() => {
  const defined: DataGridColumn<TeamRow>[] = [
    {
      id: "entity", header: "Entity", group: "Identity", size: 220, groupable: false,
      value: row => row.id, href: row => row.href, context: row => {
        const role = row.kind === "Scorecard" || row.kind === "Rule" ? roleFromId(props.scorecards ?? {}, row.id) : null;
        return [row.kind, role ? ROLE[role].label : ""].filter(Boolean).join(" · ");
      },
    },
    {
      id: "worst", header: "Weakest level", group: "Standing", size: 140,
      value: row => row.worst, sortValue: row => levelRank(row.worst), presentation: "level",
    },
    {
      id: "failing", header: "Failing rules", group: "Standing", size: 220, groupable: false,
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
const viewKey = computed(() => "seikika.grid.teams:" + location.pathname + ":" + (props.portal ?? "") + ":" + (props.viewer ?? ""));
const { grouping, columnOrder, columnVisibility, pinned, reset } = useGridView(() => viewKey.value, () => ({
  grouping: [], columnOrder: [], columnVisibility: {}, pinned: ["entity"],
}));
</script>

<template>
  <SectionCard title="Your teams’ entities">
    <p v-if="teams.length" class="sub">Members, tools and open work: <template v-for="(id, i) in teams" :key="id">{{ i ? ", " : "" }}<a :href="'#entity/' + encodeURIComponent(id)">{{ id }}</a></template></p>
    <PortalStatus v-if="result?.status !== 200" :result="result" loading="Loading your teams’ entities…" @retry="reload" />
    <div v-else-if="!owned" role="status">
      <p class="sub">Team data could not be matched to the displayed snapshot. Update the portal data to see it here.</p>
      <button type="button" @click="reload(); emit('update')">Update portal data</button>
    </div>
    <p v-else-if="!owned.length" class="sub">Your teams have no visible owned entities yet.</p>
    <template v-else>
      <p v-if="weakestLine" class="sub">{{ weakestLine }}.</p>
      <p class="sub">Weakest level first. Hide scorecards you are not working on; this browser keeps that layout.</p>
      <p v-if="mixedScorecards" class="sub">A column marked meta-standard scores a standard. Gold there means well-formed, not that the work passed. A column marked standard scores the work.</p>
      <button type="button" class="portal-reset" @click="reset">Reset columns</button>
      <DataGrid :columns="columns" :rows="rows" :row-key="row => row.id"
        :caption="rows.length + (rows.length === 1 ? ' owned entity' : ' owned entities')"
        leaf-noun="entities" :initial-sort="[{ id: 'worst' }]"
        v-model:grouping="grouping" v-model:column-order="columnOrder"
        v-model:column-visibility="columnVisibility" v-model:pinned="pinned" />
    </template>
  </SectionCard>
</template>
