<script setup lang="ts">
/**
 * The home's inventory shows the work's kinds as the catalog shows them. The portal's own model stays in the
 * meta-catalog, one link away. What the code is written in comes first, when the portal resolves languages,
 * then the `status` slot: one line on where the work stands, linking the status card below.
 */
import { computed } from "vue";
import { useCatalogSide } from "../lib/catalog-sides";
import type { Route } from "../lib/routes";
import type { Summary } from "../lib/summary";
import { splitCatalog, useWorkspace } from "../lib/workspace";
import type { CatalogReport } from "../types";
import CatalogKinds from "./CatalogKinds.vue";
import OverviewLanguages from "./OverviewLanguages.vue";

const props = defineProps<{ data: CatalogReport; summary: Summary; route: Route; compact?: boolean }>();
const workspace = useWorkspace();
const side = computed(() => splitCatalog(props.data, workspace()) ? "standard" as const : undefined);
const { groups, kindTotal, sideKinds, scored, compared } = useCatalogSide(() => props.data, () => side.value);
</script>

<template>
  <OverviewLanguages v-if="!data.publicCatalog && !compact" :data="data" />
  <slot name="status" />
  <CatalogKinds v-if="sideKinds" :preview="compact" heading="Inventory" :data="data" :summary="summary" :route="route" :groups="groups" :side="side" :other="kindTotal - sideKinds" :scored="scored" :compared="compared" />
  <OverviewLanguages v-if="compact && !data.publicCatalog" :data="data" />
</template>
