<script setup lang="ts">
/**
 * One card per extension namespace on the entity (`namespaces`): its label and facts as the
 * namespace's owner chose them, who owns it, and the package version each source runs.
 */
import { computed } from "vue";
import DataValue from "@seikika/ui/components/DataValue.vue";
import Provenance from "@seikika/ui/components/ValueProvenance.vue";
import { namespaceTrace } from "../../lib/field-provenance";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const cards = computed(() => (props.ctx.data.views?.[props.ctx.id]?.namespaces ?? []).map(card => ({
  ...card, facts: card.facts.map(fact => ({ ...fact, trace: namespaceTrace(props.ctx.data, props.ctx.id, card, fact) })),
})));
const versions = (v: Record<string, string> | undefined) => [...new Set(Object.values(v ?? {}))].join(", ");
</script>

<template>
  <div class="namespace-cards">
    <section v-for="card in cards" :key="card.namespace" class="namespace-card" :data-namespace="card.namespace">
      <h4>{{ card.label }}</h4>
      <p class="sub">
        <code>{{ card.namespace }}</code><template v-if="card.owner"> · owned by {{ card.owner }}</template>
        <template v-if="card.package"> · {{ card.package }} {{ versions(card.versions) }}</template>
      </p>
      <dl v-if="card.facts.length" class="entity-facts">
        <div v-for="f in card.facts" :key="f.field">
          <dt>{{ f.label }}</dt>
          <dd class="namespace-fact-value"><DataValue :value="f.value" :field="{ unit: f.unit ?? undefined }" />
            <Provenance v-if="f.trace" :label="f.label" :trace="f.trace" />
          </dd>
        </div>
      </dl>
    </section>
  </div>
</template>

<style scoped>
.namespace-fact-value { display:flex; flex-wrap:wrap; gap:4px; align-items:center; }
</style>
