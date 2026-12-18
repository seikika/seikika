<script setup lang="ts">
import { computed } from "vue";
import type { ReportData } from "../types";
import { standardReviews } from "../lib/standard-review";
import { guideHref } from "../lib/guide";
import { plural } from "../lib/words";

const props = defineProps<{ data: ReportData; id: string; scope?: string }>();
const item = computed(() => standardReviews(props.data,props.id)[0]);
const note = computed(() => item.value?.reviews.flatMap(review => review.checks)
  .find(c => c.outcome === "fail" && c.evidence.length)?.evidence[0]);
</script>

<template>
  <div v-if="item && !data.publicCatalog" class="quality-note">
    <b>Quality of this {{ item.part }}</b> ·
    <template v-if="item.totals.total">{{ item.totals.pass }} of {{ plural(item.totals.total,"check") }} passed.
      <span v-for="review in item.reviews" :key="review.name">{{ review.pending ? "Review pending" : review.level }} </span>
    </template>
    <template v-else>Unrated.</template>
    <div v-if="note">{{ note }}</div>
    <a :href="guideHref('standards',{scope},{entity:id})">Review this definition →</a>
  </div>
</template>

<style scoped>
.quality-note { font-size:15px; line-height:1.5; margin:12px 0; padding:12px; border-radius:8px; background:var(--color-tint); overflow-wrap:anywhere; }
.quality-note a { display:inline-block; min-height:26px; }
</style>
