<script setup lang="ts">
/** An entity page's breadcrumb: the catalog, the entity's kind, the entity. */
import { computed } from "vue";
import { enc } from "../lib/href";
import { kindTitle } from "../lib/kinds";
import { shortId } from "../lib/rings";
import type { Summary } from "../lib/summary";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary; id: string }>();
const kind = computed<string | undefined>(() => props.summary.kindOf[props.id]);
</script>

<template>
  <nav class="crumb" aria-label="Breadcrumb"><a href="#catalog">Catalog</a><span v-if="kind">{{ " / " }}<a :href="'#catalog/' + enc(kind)">{{ kindTitle(data, kind) }}</a></span>{{ " / " + shortId(id) }}</nav>
</template>
