<script setup lang="ts">
import SectionCard from "@seikika/ui/components/SectionCard.vue";
import type { LifecyclePlan } from "./types";
defineProps<{plan: LifecyclePlan}>();
</script>
<template>
  <SectionCard :title="`Lifecycle plan · ${plan.at}`" heading="h2">
    <p><strong>{{ plan.blocked ? "Gate blocked" : "Gate passed" }}</strong> · Snapshot <code>{{ plan.snapshot }}</code></p>
    <p v-if="plan.indexTree">Staged tree <code>{{ plan.indexTree }}</code></p>
    <p v-if="!plan.obligations.length && !plan.checks.length && !plan.missingScopes.length">No standards assigned at this moment.</p>
    <ul>
      <li v-for="row in plan.obligations" :key="JSON.stringify([row.entity,row.rubric,row.criterion])">
        <strong>{{ row.entity }}</strong> · {{ row.rubric }} / {{ row.criterion }} · {{ row.state }}
        <span v-if="row.recordedVerdict"> · recorded {{ row.recordedVerdict }}</span>
        · {{ row.reason }} · {{ row.enforcement }}<span v-if="row.blocked"> · blocks gate</span>
      </li>
      <li v-for="row in plan.checks" :key="JSON.stringify([row.entity,row.scorecard,row.rule])">
        {{ row.entity }} · {{ row.scorecard }} / {{ row.rule }} · {{ row.outcome }}<span v-if="row.held"> · authorized hold</span><span v-if="row.blocked"> · blocks gate</span>
      </li>
      <li v-for="row in plan.missingScopes" :key="row.rubric">
        {{ row.rubric }} · {{ row.reason }}<span v-if="row.blocked"> · blocks gate</span>
      </li>
    </ul>
  </SectionCard>
</template>
