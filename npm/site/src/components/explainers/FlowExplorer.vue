<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import FlowMap from '@seikika/ui/components/FlowMap.vue';
import StepPlayer from '@seikika/ui/components/StepPlayer.vue';
import type { FlowNode } from '@seikika/ui/flow-map';
import '@seikika/ui/components.css';
import flow from '../../data/portal-flow.json';
import { movesAt, placesAt, type PictureStep } from '../../lib/explainers';

/** Follows one event through a portal, a step at a time. */
const nodes = flow.nodes as FlowNode[];
const journeys = flow.journeys as unknown as { id: string; label: string; steps: PictureStep[] }[];
const picked = ref(journeys[0]!.id);
const at = ref(0);
watch(picked, () => { at.value = 0; });
const journey = computed(() => journeys.find(j => j.id === picked.value) ?? journeys[0]!);
</script>

<template>
  <section class="explainer not-content" aria-label="Portal walkthrough">
    <fieldset>
      <legend>Follow what happens when</legend>
      <label v-for="j in journeys" :key="j.id"><input v-model="picked" type="radio" name="journey" :value="j.id"><span>{{ j.label }}</span></label>
    </fieldset>
    <StepPlayer v-slot="{ step }" v-model="at" :steps="journey.steps" :label="journey.label">
      <p class="says">{{ step.text }}</p>
      <FlowMap :nodes="placesAt(nodes, step)" :edges="movesAt(flow.ways, step)" :label="step.title" />
    </StepPlayer>
  </section>
</template>

<style src="./explainer.css"></style>
