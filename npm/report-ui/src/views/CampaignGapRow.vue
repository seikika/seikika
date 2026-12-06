<script setup lang="ts">
/** One entity not meeting a campaign: where it comes from, the basis of the rules that block it, its gaps and what was found. */
import { hrefTo } from "../lib/nav";
import BasisBadge from "../components/BasisBadge.vue";
import { enc } from "../lib/href";

defineProps<{ row: { id: string; name: string; source: string; bases: readonly ("measured" | "judged")[]; text: string; found: string | null } }>();
</script>

<template>
  <div class="gap">
    <div><a :href="hrefTo('entity/' + enc(row.id))">{{ row.name }}</a><div class="sub" style="font-size:12px">{{ row.source }}</div></div>
    <div class="why"><BasisBadge v-for="b in row.bases" :key="b" :basis="b" mini />{{ row.bases.length ? " " : "" }}{{ row.text }}<div v-if="row.found" class="sub" style="font-size:12px">{{ "Found: " + row.found }}</div></div>
  </div>
</template>
