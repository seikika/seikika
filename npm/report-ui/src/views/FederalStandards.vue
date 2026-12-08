<script setup lang="ts">
import { computed } from "vue";
import type { ReportData, StandardStatus } from "../types";
import { entityLabel } from "../lib/explore";
import { levelName } from "../lib/campaigns";

const props = defineProps<{ data: ReportData; card?: string }>();
const statuses = computed(() => (props.data.standardStatuses ?? []).filter(status => props.card
  ? status.scorecards.includes(props.card) && (status.authority || status.state !== "current")
  : status.state !== "current"));
const source = (status: StandardStatus) => props.data.sources?.[status.source]?.title ?? status.source;

function warning(status: StandardStatus) {
  const name = source(status);
  if (status.state === "unavailable") return `The current standard could not be verified from ${name}.`;
  if (status.state === "definitions") return `${name} reports ${status.localVersion} with different definitions. Verify the package content.`;
  return status.authority
    ? `This portal uses ${status.localVersion}. ${name} publishes ${status.sourceVersion}. Update the package pin and rerun the report.`
    : `${name} uses ${status.sourceVersion}. This portal publishes ${status.localVersion}. Ask the team to update its package pin.`;
}
</script>

<template>
  <section v-for="status in statuses" :key="JSON.stringify([status.standard, status.source])" class="federal-standards">
    <template v-if="status.state !== 'current'">
      <h3>{{ status.standard }} · {{ status.state === 'version' ? 'Version mismatch' : 'Verification needed' }}</h3>
      <p>{{ warning(status) }} {{ status.authority ? 'Federal comparison is unavailable.' : 'Federal scores use this portal’s evidence.' }}</p>
    </template>
    <template v-else-if="card && status.fleets?.[card]">
      <h3>Federal fleet comparison</h3>
      <p class="sub">{{ source(status) }} · {{ status.standard }} {{ status.localVersion }}<template v-if="status.fleets[card].asOf"> · {{ status.fleets[card].asOf }}</template></p>
      <ul v-if="status.fleets[card].subjects.length">
        <li v-for="subject in status.fleets[card].subjects" :key="subject.entity">
          {{ entityLabel(data, subject.entity) }} · Local {{ levelName(subject.local ?? 'unscored') }} · Federal {{ levelName(subject.federal ?? 'unscored') }}
        </li>
      </ul>
      <p v-else>The federal report has no linked repository for this scorecard.</p>
      <p v-if="status.fleets[card].subjects.length">
        <strong>{{ status.fleets[card].peers.reduce((total, [, count]) => total + count, 0) }} peer repositories</strong>
        <template v-for="[level, count] in status.fleets[card].peers" :key="level"> · {{ count }} {{ levelName(level) }}</template>
      </p>
    </template>
  </section>
</template>

<style scoped>
.federal-standards { border-block-start: 1px solid var(--sk-border); margin-block: 1rem; padding-block: .75rem; overflow-wrap: anywhere; }
.federal-standards h3, .federal-standards p { margin-block: 0 .5rem; }
</style>
