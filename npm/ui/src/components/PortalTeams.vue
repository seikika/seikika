<script setup lang="ts">
import { computed, watch } from "vue";
import LevelBadge from "@seikika/ui/components/LevelBadge.vue";
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import { usePortalRequest } from "../requests";
import PortalStatus from "./PortalStatus.vue";

const props = defineProps<{ visibleEntities: Record<string, string>; snapshot?: string | number | null }>();
const emit = defineEmits<{ update: [] }>();
const { result, reload } = usePortalRequest(() => "/v1/views/home");
type Owned = { id: string; levels: Record<string, unknown>; failing: string[] };
const owned = computed(() => {
  if (result.value?.status !== 200 || result.value.snapshot !== String(props.snapshot)) return;
  return (result.value.body.owned as Owned[]).filter(item => Object.hasOwn(props.visibleEntities, item.id));
});
watch(() => props.snapshot, reload);
</script>

<template>
  <SectionCard title="Your teams’ entities">
    <PortalStatus v-if="result?.status !== 200" :result="result" loading="Loading your teams’ entities…" @retry="reload" />
    <div v-else-if="!owned" role="status">
      <p class="sub">Team data could not be matched to the displayed snapshot. Update the portal data to see it here.</p>
      <button type="button" @click="reload(); emit('update')">Update portal data</button>
    </div>
    <p v-else-if="!owned.length" class="sub">Your teams have no visible owned entities yet.</p>
    <template v-else>
    <p class="sub portal-table-hint">Scroll horizontally to see all columns.</p>
    <div class="portal-table-wrap" role="region" aria-label="Your teams’ entities" tabindex="0">
    <table class="portal-table">
      <thead><tr><th>Entity</th><th>Levels</th><th>Failing rules</th></tr></thead>
      <tbody>
        <tr v-for="entity in owned" :key="entity.id">
          <td><a :href="'#entity/' + encodeURIComponent(entity.id)">{{ entity.id }}</a></td>
          <td><div v-for="[name, level] in Object.entries(entity.levels)" :key="name">
            {{ name }} <LevelBadge v-if="typeof level === 'string'" :level="level" />
          </div></td>
          <td>{{ entity.failing.join(', ') || 'None' }}</td>
        </tr>
      </tbody>
    </table>
    </div>
    </template>
  </SectionCard>
</template>
