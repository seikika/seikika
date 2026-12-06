<script setup lang="ts">
/** Beside a level: whether it is its scorecard's top level, or a ceiling on the repository (`topNote`). */
import { computed } from "vue";
import type { ReportData } from "../types";
import { LEVEL_DEF, ONLY_LEVEL } from "../lib/levels";
import { capsRepo, isTop } from "../lib/rings";
import LockIcon from "./LockIcon.vue";

const props = defineProps<{ data: ReportData; name: string; level: string }>();
const caps = computed(() => capsRepo(props.data, props.name, props.level));
const top = computed(() => isTop(props.data, props.name, props.level) && !ONLY_LEVEL.has(props.level));
</script>

<template>
  <span v-if="caps" class="capnote" :title="'Its top level is ' + level + ', so the repository cannot rise above ' + level + ' until this scorecard gains a higher level'">{{ " " }}<LockIcon />{{ " at its top level, " + level + ", so it caps the repository" }}</span>
  <span v-else-if="LEVEL_DEF[level]"><span v-if="top" class="topmark">{{ " ✓ top level" }}</span><span class="sub leveldef">{{ " · " + LEVEL_DEF[level] }}</span></span>
  <span v-else-if="top" class="topmark">{{ " ✓ top level" }}</span>
</template>
