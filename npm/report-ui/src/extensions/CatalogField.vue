<script setup lang="ts">
import { computed } from "vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import ExtensionOutlet from "./ExtensionOutlet.vue";
import { useCatalogRegistry } from "./context";

const props = defineProps<{ entityId: string; kind: string; field: string; value: unknown; entityHref: (id: string) => string;
  display?: { type?: string; unit?: string } }>();
const registry = useCatalogRegistry();
const scalar = computed(() => {
  const value = props.value;
  if (typeof value === "string" || typeof value === "boolean" || typeof value === "number" && Number.isFinite(value)) return value;
});
const extension = computed(() => scalar.value !== undefined && registry?.value.field(props.kind, props.field));
</script>

<template>
  <ExtensionOutlet v-if="extension" :extension="extension" :entity-id="entityId" :kind="kind" :field="field" :value="scalar">
    <DataValue :value="value" :entity-href="entityHref" :field="display" tables />
  </ExtensionOutlet>
  <DataValue v-else :value="value" :entity-href="entityHref" :field="display" tables />
</template>
