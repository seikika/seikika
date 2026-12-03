<script setup lang="ts">
/** An entity in a kind's catalog list: its name and one level per scorecard column, linking to its page. */
import { hrefTo } from "../lib/nav";
import { computed } from "vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { roleForEntity } from "@seikika/ui/standard-role";
import { catalogEntityPath } from "../lib/routes";
import type { CatalogReport } from "../types";
import CatalogLevelCell from "./CatalogLevelCell.vue";
import type { CatalogRow } from "./catalog-types";

const props = defineProps<{ data: CatalogReport; row: CatalogRow; tpl: string; showRole?: boolean }>();
const role = computed(() => props.showRole ? roleForEntity(props.data, props.row.id) : null);
</script>

<template>
  <a :href="hrefTo(catalogEntityPath(data, row.id))" class="erow cols" :style="{ gridTemplateColumns: tpl }">
    <div class="name">{{ row.short }}<RoleMark v-if="role" :role="role" /><small v-if="row.short !== row.id" :title="row.id">{{ row.id }}</small></div>
    <template v-if="row.cells.length"><CatalogLevelCell v-for="c in row.cells" :key="c.name" :cell="c" :hidden="Boolean(row.spoken)" /></template>
    <div v-else class="badges"><span class="sub">not scored</span></div>
    <span v-if="row.spoken" class="sr">{{ row.spoken }}</span>
  </a>
</template>
