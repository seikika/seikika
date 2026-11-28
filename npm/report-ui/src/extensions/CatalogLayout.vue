<script setup lang="ts">
import { computed } from "vue";
import { catalogRegions } from "./contract";
import ExtensionOutlet from "./ExtensionOutlet.vue";
import { useCatalogRegistry } from "./context";

const props = defineProps<{ entityId: string; kind: string }>();
const registry = useCatalogRegistry();
const extension = computed(() => registry?.value.layout(props.kind));
</script>

<template>
  <ExtensionOutlet v-if="extension" :extension="extension" :entity-id="entityId" :kind="kind">
    <div v-for="region in catalogRegions" :key="region" :slot="region"><slot :name="region" /></div>
  </ExtensionOutlet>
  <template v-else v-for="region in catalogRegions" :key="region"><slot :name="region" /></template>
</template>
