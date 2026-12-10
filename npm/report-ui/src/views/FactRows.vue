<script setup lang="ts">
/**
 * An entity's featured facts, each beside the spread of the same fact across its kind: stacked
 * dots, bars or a curve with this entity marked, the peers it beats tinted when the better
 * direction is known, and the thresholds its scorecards set as dashed lines and chips.
 * A fact with no peers to compare, or no number, is a plain row.
 */
import { computed } from "vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import Distribution from "@seikika/ui/components/Distribution.vue";
import { entityNamer } from "../lib/entity-relations";
import { factText, fieldValue, kindDisplay } from "../lib/kind-display";
import { kindNoun } from "../lib/kinds";
import { factPeers } from "../lib/peers";
import type { CatalogReport } from "../types";

const props = defineProps<{ data: CatalogReport; id: string; kind: string }>();
const plural = computed(() => kindNoun(props.data, props.kind));
const others = computed(() => Math.max(0, (props.data.catalog?.[props.kind]?.length ?? 1) - 1));
const OPS: Record<string, string> = { "<=": "≤", ">=": "≥", "<": "<", ">": ">", "==": "=" };
const rows = computed(() => {
  const D = props.data;
  const fields = { ...D.entities?.[props.id]?.fields, ...D.entityOverview?.[props.id] };
  return kindDisplay(D, props.kind).facts.map(fact => {
    const raw = fieldValue(fields, fact.field);
    // A value the reader may not see keeps its lock and who can see it, not a dash.
    const redacted = raw && typeof raw === "object" && (raw as { redacted?: boolean }).redacted ? raw : undefined;
    const peers = redacted ? null : factPeers(D, props.id, props.kind, fact, plural.value, p => p === props.id ? raw : fieldValue(D.entities?.[p]?.fields, fact.field));
    const better = peers?.better;
    return {
      ...fact, redacted, text: factText(fact, raw, entityNamer(D)), peers,
      direction: better ? (better === "lower" ? "↓ lower is better" : "↑ higher is better") : "",
      directionWhy: peers?.betterFrom === "declared" ? "The kind's display says which way this fact improves." : better ? "Read from the scorecard checks on this fact." : "",
      chips: (peers?.thresholds ?? []).map(t => ({ ...t, text: `${t.level} ${OPS[t.op]} ${t.at.toLocaleString("en")}${fact.unit === "%" ? "%" : ""}`,
        title: `${t.card}: ${t.rule} needs ${OPS[t.op]} ${t.at}; ${t.met === true ? "met" : t.met === false ? "not met" : "not run"}` })),
    };
  });
});
// A fact this entity has no value for is named once, below the rows, rather than drawn as an empty row.
const recorded = computed(() => rows.value.filter(row => row.redacted || row.text !== "—"));
const missing = computed(() => rows.value.filter(row => !row.redacted && row.text === "—"));
const compared = computed(() => recorded.value.some(row => row.peers));
</script>

<template>
  <div v-if="recorded.length" class="fact-rows" role="list" aria-label="Key facts">
    <p v-if="compared" class="sub fact-rows-lede">Against {{ others.toLocaleString("en") }} other {{ plural }}.</p>
    <div v-for="row in recorded" :key="row.field" class="fact-row" :class="{ compared: row.peers }" role="listitem">
      <span class="fl" :title="row.description">{{ row.label }}<small v-if="row.direction" class="dir" :title="row.directionWhy">{{ row.direction }}</small></span>
      <span class="fv"><DataValue v-if="row.redacted" :value="row.redacted" /><template v-else>{{ row.text }}</template></span>
      <Distribution v-if="row.peers" class="fd" :values="row.peers.values" :value="row.peers.value" :better="row.peers.better" :thresholds="row.peers.thresholds" :width="172" :height="36" />
      <span v-if="row.peers" class="fw"><span class="words">{{ row.peers.words }}</span><span v-for="t in row.chips" :key="t.rule" class="thr" :data-level="t.level" :data-met="t.met" :title="t.title"><span aria-hidden="true">{{ t.met === true ? "✓" : t.met === false ? "✗" : "?" }}</span> {{ t.text }}</span></span>
    </div>
  </div>
  <p v-if="missing.length" class="sub entity-facts-missing">Not recorded in this snapshot: {{ missing.map(row => row.label).join(", ") }}.</p>
</template>
