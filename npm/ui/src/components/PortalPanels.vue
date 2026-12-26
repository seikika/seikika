<script setup lang="ts">
import { computed, watch } from "vue";
import { usePortalRequest } from "../requests";
import type { Listed } from "../panels";
import PortalPanel from "./PortalPanel.vue";

// What other tools know about the entity. Each panel is its own request, so a slow tool delays no other.
const props = defineProps<{ id: string; snapshot?: string | number | null; refreshes: number }>();
const { result, reload } = usePortalRequest(() => "/v1/entities/" + encodeURIComponent(props.id) + "/panels");
watch(() => [props.snapshot, props.refreshes], () => reload());
const panels = computed<Listed[]>(() => result.value?.status === 200 ? result.value.body.items : []);
const failed = computed(() => result.value && ![0, 200, 401, 404].includes(result.value.status));
</script>

<template>
  <p v-if="failed" class="sub" role="status">Tool panels could not be loaded. <button type="button" @click="reload">Retry tool panels</button></p>
  <div v-else-if="panels.length" class="portal-panels">
    <PortalPanel v-for="panel in panels" :id="id" :key="id + '/' + panel.name" :panel="panel" :snapshot="snapshot" :refreshes="refreshes" />
  </div>
</template>
