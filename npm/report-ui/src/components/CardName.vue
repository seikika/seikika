<script setup lang="ts">
/** A scorecard's title with its judged mark, and its id when the title differs (`cardName`). */
import { computed } from "vue";
import type { ReportData } from "../types";
import { basisCounts } from "../lib/basis";
import { title } from "../lib/rings";
import JudgedMark from "./JudgedMark.vue";

const props = defineProps<{ data: ReportData; name: string }>();
const shown = computed(() => title(props.data, props.name));
const marked = computed(() => {
  const n = basisCounts(((props.data.scorecards || {})[props.name] || {}).rules);
  return n.judged > 0 || n.measured > 0;
});
</script>

<template>
  <span class="t">{{ shown }}<template v-if="marked">{{ " " }}<JudgedMark :data="data" :name="name" /></template></span><code v-if="shown !== name" class="c">{{ name }}</code>
</template>
