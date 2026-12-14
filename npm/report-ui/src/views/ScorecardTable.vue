<script setup lang="ts">
/** Scorecards as rows: name, entities by level, the count at none and its purpose; `floors` leads with the medal (`scorecardTable`). */
import { computed } from "vue";
import { hrefTo } from "../lib/nav";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import CardName from "../components/CardName.vue";
import FloorPill from "../components/FloorPill.vue";
import LevelBar from "../components/LevelBar.vue";
import MedalIcon from "../components/MedalIcon.vue";
import ScCaption from "../components/ScCaption.vue";
import TopNote from "../components/TopNote.vue";
import { splitUnassessed } from "../lib/bars";
import { enc } from "../lib/href";
import { floorOf } from "../lib/rules";
import type { Row } from "../lib/summary";
import { scPurpose } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; rows: readonly Row[]; floors?: boolean }>();
// A missing assessment leaves an item at the starting level without a failed judgment.
const entries = computed(() => props.rows.map(row => {
  const parts = splitUnassessed(props.data, row.name, row.parts);
  const pending = parts.find(part => part.level === "none" && part.hollow)?.n ?? 0;
  return { row, parts, pending };
}));
</script>

<template>
  <div class="rows">
    <div class="rows-head"><span>Scorecard</span><span class="dist">Entities by level</span><span>{{ rows.some(r => r.scored) ? "At none" : "Status" }}</span></div>
    <a v-for="{ row: r, parts, pending } in entries" :key="r.name" :href="hrefTo('scorecard/' + enc(r.name))" class="row">
      <div v-if="floors" class="medal-col">
        <MedalIcon :level="floorOf(data, r.name) || 'not scored'" :size="30" />
        <div><CardName :data="data" :name="r.name" /><RoleMark v-if="scorecardRole(r.sc)" :role="scorecardRole(r.sc)!" /><span class="weakest">{{ "weakest " }}<FloorPill v-if="floorOf(data, r.name)" :data="data" :name="r.name" /><template v-else>not scored</template><TopNote v-if="floorOf(data, r.name)" :data="data" :name="r.name" :level="floorOf(data, r.name)!" /></span></div>
      </div>
      <div v-else><CardName :data="data" :name="r.name" /><RoleMark v-if="scorecardRole(r.sc)" :role="scorecardRole(r.sc)!" /></div>
      <div class="dist"><LevelBar :parts="parts" /><div class="sub" style="font-size:12px;margin-top:4px"><ScCaption :data="data" :row="r" split /></div></div>
      <div class="num" :class="{ bad: r.none > pending }">
        <strong>{{ r.scored ? String(r.none) : "—" }}</strong>
        <span v-if="!r.scored">Not scored</span>
        <span v-else-if="pending && pending === r.none">Unassessed</span>
        <span v-else>at none<template v-if="pending"> · {{ pending }} unassessed</template></span>
      </div>
      <span v-if="scPurpose(r.sc)" :class="'rp' + (floors ? ' in' : '')">{{ scPurpose(r.sc) }}</span>
    </a>
  </div>
</template>
