<script setup lang="ts">
import { ref } from 'vue';
import FlowMap from '@seikika/ui/components/FlowMap.vue';
import StepPlayer from '@seikika/ui/components/StepPlayer.vue';
import type { FlowNode } from '@seikika/ui/flow-map';
import '@seikika/ui/components.css';
import move from '../../data/backstage-move.json';
import guide from '../../../.generated/backstage-move.json';
import { inEdition, placesAt, type PictureStep } from '../../lib/explainers';

/** The stages of a move from Backstage: who is served by what, and how to go back. */
const props = defineProps<{ /** Astro's BASE_URL. */ base: string }>();
type Stage = PictureStep & { guide: number[]; back: string };
const nodes = move.nodes as FlowNode[];
const stages = move.stages as unknown as Stage[];
const at = ref(1);
const steps = (stage: Stage) => guide.steps.filter(s => stage.guide.includes(s.n));
</script>

<template>
  <section class="explainer not-content" aria-label="Stages of the move">
    <StepPlayer v-slot="{ step }" v-model="at" :steps="stages" label="Move from Backstage to Seikika">
      <p class="says">{{ step.text }}</p>
      <FlowMap :nodes="placesAt(nodes, step)" :edges="step.edges" :label="step.title" />
      <dl>
        <div><dt>To go back</dt><dd>{{ step.back }}</dd></div>
        <div v-if="step.guide.length"><dt>In the guide</dt><dd><template v-for="(s, i) in steps(step)" :key="s.n"><template v-if="i">, </template><a :href="inEdition(s.href, props.base)">{{ s.n }}. {{ s.title }}</a></template></dd></div>
      </dl>
    </StepPlayer>
  </section>
</template>

<style src="./explainer.css"></style>
<style scoped>
dl { display: grid; grid-template-columns: repeat(auto-fit, minmax(15rem, 1fr)); gap: .75rem 1.5rem; margin: 1.25rem 0 0; }
dl div { margin: 0; }
dt { font-weight: 700; }
dd { margin: 0; }
</style>
