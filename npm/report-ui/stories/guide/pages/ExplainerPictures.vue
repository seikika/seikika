<script setup lang="ts">
import { ref } from "vue";
import GuidePage from "../GuidePage.vue";
import GuideSection from "../GuideSection.vue";
import Example from "../Example.vue";
import SpecTable from "../SpecTable.vue";
import FlowMap from "@seikika/ui/components/FlowMap.vue";
import LayerMap from "@seikika/ui/components/LayerMap.vue";
import StepPlayer from "@seikika/ui/components/StepPlayer.vue";
import type { FlowEdge, FlowNode } from "@seikika/ui/flow-map";

const nodes: FlowNode[] = [
  { id: "team", label: "Payments team", col: 0, row: 0 },
  { id: "job", label: "Nightly job", col: 0, row: 1 },
  { id: "queue", label: "Queue", detail: "keeps order", col: 1, row: 0.5 },
  { id: "ledger", label: "Ledger", detail: "one writer", col: 2, row: 0.5 },
];
const steps: { title: string; text: string; active: string[]; edges: FlowEdge[] }[] = [
  { title: "Send", text: "The team sends a payment to the queue.", active: ["team", "queue"], edges: [{ from: "team", to: "queue", label: "payment" }, { from: "job", to: "queue", label: "", idle: true }, { from: "queue", to: "ledger", label: "", idle: true }] },
  { title: "Write", text: "The ledger takes payments in order.", active: ["queue", "ledger"], edges: [{ from: "team", to: "queue", label: "", idle: true }, { from: "job", to: "queue", label: "", idle: true }, { from: "queue", to: "ledger", label: "next payment" }] },
  { title: "Correct", text: "A nightly job sends corrections the same way.", active: ["job", "queue", "ledger"], edges: [{ from: "team", to: "queue", label: "", idle: true }, { from: "job", to: "queue", label: "corrections" }, { from: "queue", to: "ledger", label: "next payment" }] },
];
const at = ref(0);
const placed = (active: string[]) => nodes.map(n => ({ ...n, state: active.includes(n.id) ? "active" as const : "quiet" as const }));
const layers = [
  { id: "apps", label: "Apps", detail: "Each team releases its own.", blocks: [{ id: "web", label: "Web shop" }, { id: "pos", label: "Till" }, { id: "back", label: "Back office" }] },
  { id: "services", label: "Shared services", blocks: [{ id: "pay", label: "Payments", note: "3 replicas" }, { id: "stock", label: "Stock", note: "2 replicas" }] },
  { id: "libs", label: "Libraries", dense: true, blocks: ["money", "dates", "auth", "logging", "retry"].map(id => ({ id, label: id })) },
];
const uses: Record<string, string[]> = { "Nothing": [], "Refund": ["back", "pay", "money", "auth"], "Sale": ["pos", "pay", "stock", "money"] };
const picked = ref("Refund");
</script>

<template>
  <GuidePage kicker="Components" title="Explainers" lede="Pictures that show a system at work, built from data so they can be generated and checked. The docs site draws Seikika's own architecture and the move from Backstage with them."
    :sections="[['flow', 'FlowMap and StepPlayer'], ['layers', 'LayerMap'], ['use', 'When to use which'], ['props', 'Props']]">
    <GuideSection id="flow" title="FlowMap and StepPlayer" intro="Keep the places still and change what is lit, so the reader sees what moved. Label each arrow with what travels along it.">
      <Example layout="stack">
        <StepPlayer v-slot="{ step }" v-model="at" :steps="steps" label="How a payment is recorded">
          <p>{{ step.text }}</p>
          <FlowMap :nodes="placed(step.active)" :edges="step.edges" :label="step.title" />
        </StepPlayer>
      </Example>
    </GuideSection>
    <GuideSection id="layers" title="LayerMap" intro="What a system is made of, and what one feature needs of it.">
      <Example layout="stack">
        <div class="sk-segmented" role="group" aria-label="Show what a task uses">
          <button v-for="(_, name) in uses" :key="name" type="button" :aria-pressed="picked === name" @click="picked = String(name)">{{ name }}</button>
        </div>
        <LayerMap :layers="layers" :lit="uses[picked]" label="The shop's systems" />
      </Example>
    </GuideSection>
    <GuideSection id="use" title="When to use which">
      <SpecTable :head="['The reader asks', 'Use']" :rows="[
        ['What happens, and in what order?', 'FlowMap inside a StepPlayer'],
        ['What changes between these options?', 'FlowMap inside a StepPlayer, one option for each step'],
        ['What is this made of, and which parts does a feature use?', 'LayerMap'],
        ['Which entities does this one depend on?', 'RelationGraph, which reads the catalog'],
      ]" />
    </GuideSection>
    <GuideSection id="props" title="Props">
      <SpecTable :head="['Component', 'Prop', 'Type', 'Default']" :code="[1, 2, 3]" :rows="[
        ['FlowMap', 'nodes', '{ id, label, detail?, col, row, state? }[]', '—'],
        ['FlowMap', 'edges', '{ from, to, label, idle? }[]', '—'],
        ['FlowMap', 'label', 'string', '—'],
        ['StepPlayer', 'steps · label', '{ title }[] · string', '—'],
        ['StepPlayer', 'v-model', 'number, from 0', '0'],
        ['LayerMap', 'layers · label', '{ id, label, detail?, dense?, blocks }[] · string', '—'],
        ['LayerMap', 'lit', 'string[] of block ids', '[]'],
      ]" />
    </GuideSection>
  </GuidePage>
</template>
