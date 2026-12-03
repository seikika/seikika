<script setup lang="ts">
/** A standard capped at its top level is unblocked by whoever owns it adding the next level (`stuckNote`). */
import { computed } from "vue";
import type { ReportData } from "../types";
import { ownerName } from "../lib/campaigns";
import { enc } from "../lib/href";

const props = defineProps<{ data: ReportData; name: string; next: string }>();
const owner = computed(() => ownerName(((props.data.scorecards || {})[props.name] || {}).owner));
</script>

<template>
  <span class="sub">{{ " needs a " + next + " level defined" + (owner ? " by its owner, " + owner : "") + ": " }}<a :href="'#scorecard/' + enc(name)">see its levels →</a></span>
</template>
