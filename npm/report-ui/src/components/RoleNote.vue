<script setup lang="ts">
/** A note naming each role present in a list; one role still gets its sentence (`roleNote`). */
import { computed } from "vue";
import RoleMark from "@seikika/ui/components/RoleMark.vue";
import { ROLE, type StandardRole } from "@seikika/ui/standard-role";

const props = defineProps<{ roles: readonly (StandardRole | null | undefined)[] }>();
const shown = computed(() => (["standard", "meta"] as const).filter(role => props.roles.includes(role)));
</script>

<template>
  <div v-if="shown.length" class="sk-role-key" role="note" :aria-label="shown.length > 1 ? 'Standards and meta-standards' : ROLE[shown[0]].label">
    <p v-for="role in shown" :key="role"><RoleMark :role="role" /><span>{{ ROLE[role].detail }}</span></p>
  </div>
</template>
