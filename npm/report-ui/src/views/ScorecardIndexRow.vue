<script setup lang="ts">
/** One scorecard on the scorecards index: its medal, name, entities by level, lowest level and purpose. */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { scorecardRole } from "@seikika/ui/standard-role";
import CardName from "../components/CardName.vue";
import FloorPill from "../components/FloorPill.vue";
import LevelBar from "../components/LevelBar.vue";
import LockIcon from "../components/LockIcon.vue";
import MedalIcon from "../components/MedalIcon.vue";
import ScCaption from "../components/ScCaption.vue";
import { splitUnassessed } from "../lib/bars";
import { enc } from "../lib/href";
import { ONLY_LEVEL } from "../lib/levels";
import { capsRepo, isTop } from "../lib/rings";
import { floorOf } from "../lib/rules";
import type { Row } from "../lib/summary";
import { fmt, scPurpose } from "../lib/words";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; row: Row }>();
const floor = computed(() => floorOf(props.data, props.row.name));
const role = computed(() => scorecardRole(props.row.sc));
const purpose = computed(() => scPurpose(props.row.sc));
</script>

<template>
  <a :href="hrefTo('scorecard/' + enc(row.name))" class="sc-row">
    <MedalIcon :level="floor || 'not scored'" :size="26" />
    <div class="sc-name"><CardName :data="data" :name="row.name" /><RoleMark v-if="role" :role="role" /></div>
    <div class="sc-dist"><LevelBar :parts="splitUnassessed(data, row.name, row.parts)" /><small><ScCaption :data="data" :row="row" /></small></div>
    <div class="sc-weak"><FloorPill v-if="floor" :data="data" :name="row.name" /><span v-else class="sub">not scored</span><small v-if="row.none" class="bad">{{ fmt(row.none) + " at none" }}</small><small
      v-else-if="floor && capsRepo(data, row.name, floor)" class="capnote"><LockIcon />{{ " at its top level, so it caps the repository" }}</small><small
      v-else-if="floor && isTop(data, row.name, floor) && !ONLY_LEVEL.has(floor)" class="topmark">✓ top level</small></div>
    <span v-if="purpose" class="sc-why">{{ purpose }}</span>
  </a>
</template>
