<script setup lang="ts">
/** An entity page's breadcrumb: the catalog, the entity's kind, the entity. */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import { kindRole } from "@seikika/ui/standard-role";
import { hasBothRoles } from "../lib/roles";
import { kindListPath } from "../lib/routes";
import { kindTitle } from "../lib/kinds";
import { shortId } from "../lib/rings";
import type { Summary } from "../lib/summary";
import type { ReportData } from "../types";

const props = defineProps<{ data: ReportData; summary: Summary; id: string }>();
const kind = computed<string | undefined>(() => props.summary.kindOf[props.id]);
// An entity of the portal's own model lives in the meta-catalog.
const meta = computed(() => hasBothRoles(props.data) && kindRole(kind.value, props.data.kinds) === "meta");
</script>

<template>
  <nav class="crumb" aria-label="Breadcrumb"><a :href="hrefTo(meta ? 'catalog?role=meta' : 'catalog')">{{ meta ? "Meta-catalog" : "Catalog" }}</a><span v-if="kind">{{ " / " }}<a :href="hrefTo(kindListPath(kind, meta ? 'meta' : undefined, data.kinds))">{{ kindTitle(data, kind) }}</a></span>{{ " / " + shortId(id) }}</nav>
</template>
