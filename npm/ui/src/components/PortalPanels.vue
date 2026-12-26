<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { holdFocus } from "../focus";
import { usePortalRequest } from "../requests";
import type { Listed } from "../panels";
import PortalPanel from "./PortalPanel.vue";

// What other tools know about the entity. Each panel is its own request, so a slow tool delays no other.
const props = defineProps<{ id: string; snapshot?: string | number | null; refreshes: number }>();
const { result, reload } = usePortalRequest(() => "/v1/entities/" + encodeURIComponent(props.id) + "/panels");
watch(() => [props.snapshot, props.refreshes], () => reload());
const panels = computed<Listed[]>(() => result.value?.status === 200 ? result.value.body.items : []);
const failed = computed(() => result.value && ![0, 200, 401, 404].includes(result.value.status));
const again = ref<HTMLElement>();
let giveBack: ReturnType<typeof holdFocus> | undefined;
function retry() {
  giveBack = holdFocus();
  reload();
}
watch(result, (response) => {
  if (!response) return;
  void giveBack?.(() => again.value);
  giveBack = undefined;
});
</script>

<template>
  <p v-if="failed" class="sub" role="status">Tool panels could not be loaded. <button ref="again" type="button" @click="retry">Retry tool panels</button></p>
  <div v-else-if="panels.length" class="portal-panels">
    <PortalPanel v-for="panel in panels" :id="id" :key="id + '/' + panel.name" :panel="panel" :snapshot="snapshot" :refreshes="refreshes" />
  </div>
</template>
