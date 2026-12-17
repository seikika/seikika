<script setup lang="ts">
import { computed } from "vue";
import type { PublicationTrace } from "../model/subjects";
import { publication } from "../lib/federation-directory";

const props = defineProps<{ trace: PublicationTrace; compact?: boolean; expanded?: boolean }>();
const issue = computed(() => props.trace.attention);
const status = computed(() => {
  const hop = issue.value;
  if (!hop) return props.trace.unknown ? "Freshness unknown" : "Reported fresh";
  let state = "Stale";
  if (hop.status === "unavailable") state = "Unavailable";
  else if (hop.refreshError) state = "Refresh failed";
  return hop.recipient ? state + " at " + hop.recipient : state;
});
const day = (stamp: string) => /^\d{4}-\d\d-\d\dT/.test(stamp) ? stamp.slice(0,10) : stamp;
</script>

<template>
  <div class="receipt" :class="{ caution:issue }">
    <strong>{{ status }}</strong>
    <span v-if="trace.asOf"> · Oldest data <time :datetime="trace.asOf">{{ day(trace.asOf) }}</time></span>
    <span v-if="issue?.maxStaleness"> · {{ issue.maxStaleness }} limit</span>
    <template v-if="!compact">
      <div v-if="issue">Verify the current result before acting.</div>
      <details v-if="trace.hops.length" :open="expanded">
        <summary>Publication path · {{ trace.hops.length }} {{ trace.hops.length === 1 ? 'handoff' : 'handoffs' }}</summary>
        <ol>
          <li v-for="hop in trace.hops" :key="hop.from">
            <a :href="publication(hop.from)">{{ hop.publisher }}</a> →
            <a v-if="hop.recipient" :href="publication(hop.to)">{{ hop.recipient }}</a>
            <span v-else>Unknown recipient</span>
            <div>Reported {{ hop.status }} · {{ hop.maxStaleness ? hop.maxStaleness + ' limit' : 'No age limit supplied' }}</div>
            <div v-if="hop.refreshError"><strong>Refresh failed</strong> · {{ hop.refreshError }}</div>
            <div>Oldest data · {{ hop.asOf || 'Unknown' }}</div>
            <div>Accepted · {{ hop.acceptedAt || 'Unknown' }} <span v-if="hop.transport">via {{ hop.transport === "path" ? "local file" : hop.transport }}</span></div>
            <div v-if="hop.commit">Source commit · <code>{{ hop.commit }}</code></div>
          </li>
        </ol>
        <div v-if="trace.incomplete">Part of the publication path is missing.</div>
        Status reflects each recipient’s decision at report time. The oldest data can belong to another check.
      </details>
    </template>
  </div>
</template>

<style scoped>
.receipt { margin-block:.4rem; color:var(--fg); font-size:.9rem; font-weight:400; line-height:1.5; overflow-wrap:anywhere; }
.receipt.caution { padding:.4rem .65rem; border-inline-start:3px solid var(--warn,currentColor); background:var(--card); }
.receipt time { display:inline; white-space:nowrap; color:inherit; font-weight:inherit; }
.receipt ol { margin:0 0 .5rem; padding-left:1.25rem; }
.receipt li { padding:.35rem 0; }
.receipt summary { cursor:pointer; font-weight:550; padding-block:.45rem; }
</style>
