<script setup lang="ts">
/**
 * The home's first section: the work's kinds as the catalog shows them, so a reader starts from what
 * the portal knows about, breadth first, before how it stands. The portal's own model stays in the
 * meta-catalog, one link away. What the code is written in comes first, when the portal resolves languages,
 * then the `status` slot: one line on where the work stands, linking the status card below.
 */
import { computed } from "vue";
import { useCatalogSide } from "../lib/catalog-sides";
import { hasBothRoles } from "../lib/roles";
import type { Route } from "../lib/routes";
import type { Summary } from "../lib/summary";
import type { CatalogReport } from "../types";
import CatalogKinds from "./CatalogKinds.vue";
import OverviewLanguages from "./OverviewLanguages.vue";

const props = defineProps<{ data: CatalogReport; summary: Summary; route: Route }>();
const side = computed(() => !props.data.publicCatalog && hasBothRoles(props.data) ? "standard" as const : undefined);
const { groups, kindTotal, sideKinds, scored, compared } = useCatalogSide(() => props.data, () => side.value);
</script>

<template>
  <OverviewLanguages v-if="!data.publicCatalog" :data="data" />
  <slot name="status" />
  <CatalogKinds v-if="sideKinds" heading="Inventory" :data="data" :summary="summary" :route="route" :groups="groups" :side="side" :other="kindTotal - sideKinds" :scored="scored" :compared="compared" />
</template>
